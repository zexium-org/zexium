#include <QLoggingCategory>
#include <rhi/qrhi.h>
#include <zexium/ui/composite_pipeline.hpp>
#include <zexium/ui/composite_renderer_item.hpp>
#include <zexium/ui/input_texture_cache.hpp>
#include <zexium/ui/legacy/effect_model.hpp>

namespace zexium::UI {

Q_LOGGING_CATEGORY(lcCompositeRenderer, "zexium.composite")

namespace {

const QColor kBackground{0x0a, 0x0a, 0x0a};
const QRhiDepthStencilClearValue kDepthStencilClear{1.0F, 0};

class CompositeRenderer final : public QQuickRhiItemRenderer {
  public:
    void initialize(QRhiCommandBuffer *) override {
        if (m_rhi != rhi()) {
            m_pipeline.reset();
            m_inputs.reset();
            m_rhi = rhi();
            m_inputs = std::make_unique<InputTextureCache>(m_rhi);
            m_pipeline = std::make_unique<CompositePipeline>(m_rhi);
        }
        m_pipeline->releaseOutput();
    }

    void synchronize(QQuickRhiItem *item) override {
        auto *source = static_cast<CompositeRendererItem *>(item);
        m_store = source->frameStore();
        const CompositeSnapshot &latest = source->snapshot();
        if (source->revision() == m_revision) {
            return;
        }
        m_revision = source->revision();
        m_snapshot = latest;
        qCDebug(lcCompositeRenderer) << "snapshot rev" << m_revision << "frame" << m_snapshot.frame << "clips" << m_snapshot.clips.size() << "groups" << m_snapshot.groups.size();
    }

    void render(QRhiCommandBuffer *cb) override {
        if (m_inputs->isAvailable() && m_pipeline->isAvailable()) {
            m_inputs->update(cb, m_snapshot.clips, m_store);
            const std::vector<DrawItem> items = buildDrawList(m_snapshot, [this](int clipId) -> QSize { return m_inputs->textureSize(clipId); });
            m_pipeline->composite(cb, QSize(m_snapshot.width, m_snapshot.height), items, *m_inputs);
        }
        m_pipeline->present(cb, renderTarget(), kBackground, kDepthStencilClear);
    }

  private:
    QRhi *m_rhi = nullptr;
    std::unique_ptr<InputTextureCache> m_inputs;
    std::unique_ptr<CompositePipeline> m_pipeline;
    const Core::VideoFrameStore *m_store = nullptr;
    CompositeSnapshot m_snapshot;
    quint64 m_revision = 0;
};

} // namespace

CompositeRendererItem::CompositeRendererItem(QQuickItem *parent) : QQuickRhiItem(parent) {
    setFixedColorBufferWidth(m_projectWidth);
    setFixedColorBufferHeight(m_projectHeight);
}

CompositeRendererItem::~CompositeRendererItem() = default;

auto CompositeRendererItem::createRenderer() -> QQuickRhiItemRenderer * { return new CompositeRenderer; }

void CompositeRendererItem::setClipModel(const QVariantList &clips) {
    if (assign(m_clipModel, clips)) {
        rewireEffectSignals();
        emit clipModelChanged();
    }
}

void CompositeRendererItem::setLayerStates(const QVariantMap &states) {
    if (assign(m_layerStates, states)) {
        emit layerStatesChanged();
    }
}

void CompositeRendererItem::setSceneId(int sceneId) {
    if (assign(m_sceneId, sceneId)) {
        emit sceneIdChanged();
    }
}

void CompositeRendererItem::setProjectWidth(int width) {
    if (assign(m_projectWidth, width)) {
        setFixedColorBufferWidth(width);
        emit projectWidthChanged();
    }
}

void CompositeRendererItem::setProjectHeight(int height) {
    if (assign(m_projectHeight, height)) {
        setFixedColorBufferHeight(height);
        emit projectHeightChanged();
    }
}

void CompositeRendererItem::setCurrentFrame(int frame) {
    if (assign(m_currentFrame, frame)) {
        emit currentFrameChanged();
    }
}

void CompositeRendererItem::setFrameStore(QObject *store) {
    auto *typed = qobject_cast<Core::VideoFrameStore *>(store);
    if (m_frameStore == typed) {
        return;
    }
    if (m_frameStore) {
        m_frameStore->disconnect(this);
    }
    m_frameStore = typed;
    if (typed != nullptr) {
        connect(typed, &Core::VideoFrameStore::frameUpdated, this, [this]() -> void { update(); });
    }
    update();
    emit frameStoreChanged();
}

auto CompositeRendererItem::frameStoreObject() const -> QObject * { return m_frameStore.data(); }

void CompositeRendererItem::setFps(double fps) {
    if (assign(m_fps, fps)) {
        emit fpsChanged();
    }
}

auto CompositeRendererItem::snapshot() -> const CompositeSnapshot & {
    if (m_dirty) {
        m_dirty = false;
        CompositeSnapshot next = buildCompositeSnapshot({
            .clips = m_clipModel,
            .layerStates = m_layerStates,
            .sceneId = m_sceneId,
            .width = m_projectWidth,
            .height = m_projectHeight,
            .frame = m_currentFrame,
            .fps = m_fps,
        });
        if (next != m_snapshot) {
            m_snapshot = std::move(next);
            ++m_revision;
        }
    }
    return m_snapshot;
}

void CompositeRendererItem::markDirty() {
    m_dirty = true;
    update();
}

void CompositeRendererItem::rewireEffectSignals() {
    m_effectScope = std::make_unique<QObject>();
    for (const QVariant &entry : std::as_const(m_clipModel)) {
        for (EffectModel *model : effectModelsOf(entry.toMap())) {
            for (const auto changedSignal : {&EffectModel::paramsChanged, &EffectModel::keyframeTracksChanged, &EffectModel::enabledChanged}) {
                connect(model, changedSignal, m_effectScope.get(), [this]() -> void { markDirty(); });
            }
        }
    }
}

} // namespace zexium::UI
