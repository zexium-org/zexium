#include "input_texture_cache.hpp"
#include "shader_loader.hpp"
#include "text_rasterizer.hpp"
#include "video_frame_store.hpp"
#include <QLoggingCategory>
#include <QScopeGuard>
#include <algorithm>
#include <unordered_set>

using namespace Qt::StringLiterals;

namespace zexium::UI {

Q_LOGGING_CATEGORY(lcInputTextures, "zexium.composite.inputs")

namespace {

constexpr int kThreadGroupSize = 8;
constexpr int kOutputBinding = 0;
constexpr int kPlaneBinding = 1;
constexpr int kParamsBinding = 4;
constexpr int kPlaneSlots = 3;
constexpr int kHighDefinitionHeight = 720;
constexpr int kRgba16BytesPerPixel = 8;

/// std140 レイアウトと 1:1 対応する。input_to_linear.comp の Params ブロックと同期させること。
struct alignas(16) ConvertParams {
    qint32 width;
    qint32 height;
    qint32 mode;
    qint32 premultiplied;
    float codeScale;
    float lumaMin;
    float lumaRange;
    float chromaMid;
    float chromaRange;
    float matrix709;
    float unused0;
    float unused1;
};
static_assert(sizeof(ConvertParams) == 48);

/// 契約: 戻り値は src から size バイトを複製した独立バッファ。src の寿命に依存しない。
/// 安全性: 呼び出し側が [src, src+size) の読み取り可能性を保証する（QImage::sizeInBytes / QVideoFrame::mappedBytes 由来）。
/// uchar と char は別名アクセスが許可された型であり、reinterpret_cast による読み取りはエイリアシング規則に抵触しない。
auto copyBytes(const uchar *src, qsizetype size) -> QByteArray { return QByteArray(reinterpret_cast<const char *>(src), size); }

auto groupCount(int pixels) -> int { return (pixels + kThreadGroupSize - 1) / kThreadGroupSize; }

} // namespace

InputTextureCache::InputTextureCache(QRhi *rhi) : m_rhi(rhi) {
    if (!rhi->isFeatureSupported(QRhi::Compute)) {
        qCWarning(lcInputTextures) << "QRhi compute is not supported";
        return;
    }
    const std::optional<QShader> shader = loadCommonShader("input_to_linear.comp"_L1);
    if (!shader) {
        return;
    }

    m_sampler.reset(rhi->newSampler(QRhiSampler::Nearest, QRhiSampler::Nearest, QRhiSampler::None, QRhiSampler::ClampToEdge, QRhiSampler::ClampToEdge));
    m_dummy.reset(rhi->newTexture(QRhiTexture::RGBA8, QSize(1, 1)));
    m_dummyOutput.reset(rhi->newTexture(QRhiTexture::RGBA16F, QSize(1, 1), 1, QRhiTexture::UsedWithLoadStore));
    m_dummyParams.reset(rhi->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(ConvertParams)));
    if (!m_sampler->create() || !m_dummy->create() || !m_dummyOutput->create() || !m_dummyParams->create()) {
        qCWarning(lcInputTextures) << "layout resources creation failed";
        return;
    }
    m_layoutSrb = buildBindings(m_dummyOutput.get(), {m_dummy.get(), m_dummy.get(), m_dummy.get()}, m_dummyParams.get());
    if (!m_layoutSrb) {
        return;
    }

    auto pipeline = std::unique_ptr<QRhiComputePipeline>(rhi->newComputePipeline());
    pipeline->setShaderStage({QRhiShaderStage::Compute, *shader});
    pipeline->setShaderResourceBindings(m_layoutSrb.get());
    if (!pipeline->create()) {
        qCWarning(lcInputTextures) << "compute pipeline creation failed";
        return;
    }
    m_pipeline = std::move(pipeline);
}

InputTextureCache::~InputTextureCache() = default;

auto InputTextureCache::linearTexture(int clipId) const -> QRhiTexture * {
    const auto it = m_entries.find(clipId);
    return (it != m_entries.end() && it->second.valid) ? it->second.output.get() : nullptr;
}

auto InputTextureCache::textureSize(int clipId) const -> QSize {
    const auto it = m_entries.find(clipId);
    return (it != m_entries.end() && it->second.valid) ? it->second.size : QSize();
}

auto InputTextureCache::payloadFromImage(const QImage &image, bool premultiplied) -> std::optional<Payload> {
    if (image.isNull()) {
        return std::nullopt;
    }
    const QImage rgba = image.convertToFormat(premultiplied ? QImage::Format_RGBA8888_Premultiplied : QImage::Format_RGBA8888);
    Payload payload{.format = Format::Rgba8, .size = rgba.size(), .premultiplied = premultiplied, .planeCount = 1};
    payload.planes[0] = {copyBytes(rgba.constBits(), rgba.sizeInBytes()), static_cast<int>(rgba.bytesPerLine()), rgba.size(), QRhiTexture::RGBA8};
    return payload;
}

auto InputTextureCache::payloadFromFrame(QVideoFrame frame) -> std::optional<Payload> {
    if (!frame.isValid() || !frame.map(QVideoFrame::ReadOnly)) {
        return std::nullopt;
    }
    const auto unmap = qScopeGuard([&frame]() -> void { frame.unmap(); });

    const QSize size = frame.size();
    const QSize chroma((size.width() + 1) / 2, (size.height() + 1) / 2);
    const auto plane = [&frame](int index, QSize planeSize, QRhiTexture::Format format) -> PlaneData {
        const qsizetype stride = frame.bytesPerLine(index);
        const qsizetype bytes = std::min<qsizetype>(frame.mappedBytes(index), stride * planeSize.height());
        return {copyBytes(frame.bits(index), bytes), static_cast<int>(stride), planeSize, format};
    };

    Payload payload;
    payload.size = size;
    switch (frame.pixelFormat()) {
    case QVideoFrameFormat::Format_NV12:
        payload.format = Format::Nv12;
        payload.planes[0] = plane(0, size, QRhiTexture::R8);
        payload.planes[1] = plane(1, chroma, QRhiTexture::RG8);
        payload.planeCount = 2;
        break;
    case QVideoFrameFormat::Format_YUV420P:
        payload.format = Format::Yuv420p;
        payload.planes[0] = plane(0, size, QRhiTexture::R8);
        payload.planes[1] = plane(1, chroma, QRhiTexture::R8);
        payload.planes[2] = plane(2, chroma, QRhiTexture::R8);
        payload.planeCount = 3;
        break;
    case QVideoFrameFormat::Format_P010:
        payload.format = Format::P010;
        payload.planes[0] = plane(0, size, QRhiTexture::R16);
        payload.planes[1] = plane(1, chroma, QRhiTexture::RG16);
        payload.planeCount = 2;
        break;
    case QVideoFrameFormat::Format_RGBA8888:
        // デコーダは RGBA64LE も Format_RGBA8888 として包むため、行バイト数で判別する。
        // RGBA16 は幅 2 倍の RG16 テクスチャとして扱う（テクセル 2x = RG、2x+1 = BA）。
        if (frame.bytesPerLine(0) >= size.width() * kRgba16BytesPerPixel) {
            payload.format = Format::Rgba16;
            payload.planes[0] = plane(0, QSize(size.width() * 2, size.height()), QRhiTexture::RG16);
        } else {
            payload.format = Format::Rgba8;
            payload.planes[0] = plane(0, size, QRhiTexture::RGBA8);
        }
        payload.planeCount = 1;
        break;
    default:
        qCWarning(lcInputTextures) << "unsupported pixel format" << frame.pixelFormat();
        return std::nullopt;
    }
    return payload;
}

auto InputTextureCache::loadPayload(const ClipSnapshot &clip, const Entry &entry, const Core::VideoFrameStore *store, quint64 &generation) -> std::optional<Payload> {
    if (clip.kind == ClipKind::Text) {
        if (entry.valid && entry.text == clip.text) {
            return std::nullopt;
        }
        return payloadFromImage(rasterizeText(clip.text), true);
    }
    if (store == nullptr) {
        return std::nullopt;
    }
    const QString key = QString::number(clip.id);
    generation = store->generation(key);
    if (entry.valid && entry.generation == generation) {
        return std::nullopt;
    }
    if (clip.kind == ClipKind::Image) {
        if (auto payload = payloadFromImage(store->frame(key), false)) {
            return payload;
        }
    }
    return payloadFromFrame(store->videoFrame(key));
}

auto InputTextureCache::buildBindings(QRhiTexture *output, const std::array<QRhiTexture *, 3> &planes, QRhiBuffer *params) const -> std::unique_ptr<QRhiShaderResourceBindings> {
    auto srb = std::unique_ptr<QRhiShaderResourceBindings>(m_rhi->newShaderResourceBindings());
    std::vector<QRhiShaderResourceBinding> bindings;
    bindings.push_back(QRhiShaderResourceBinding::imageLoadStore(kOutputBinding, QRhiShaderResourceBinding::ComputeStage, output, 0));
    for (int i = 0; i < kPlaneSlots; ++i) {
        bindings.push_back(QRhiShaderResourceBinding::sampledTexture(kPlaneBinding + i, QRhiShaderResourceBinding::ComputeStage, planes[i], m_sampler.get()));
    }
    bindings.push_back(QRhiShaderResourceBinding::uniformBuffer(kParamsBinding, QRhiShaderResourceBinding::ComputeStage, params));
    srb->setBindings(bindings.cbegin(), bindings.cend());
    if (!srb->create()) {
        qCWarning(lcInputTextures) << "shader resource bindings creation failed";
        return nullptr;
    }
    return srb;
}

auto InputTextureCache::ensureResources(Entry &entry, const Payload &payload) -> bool {
    if (entry.output && entry.format == payload.format && entry.size == payload.size) {
        return true;
    }
    ++m_epoch;
    entry.valid = false;
    entry.srb.reset();
    entry.params.reset();
    entry.output.reset();
    for (auto &plane : entry.planes) {
        plane.reset();
    }

    if (!m_rhi->isTextureFormatSupported(QRhiTexture::RGBA16F, QRhiTexture::UsedWithLoadStore)) {
        return false;
    }
    std::array<QRhiTexture *, kPlaneSlots> bound{m_dummy.get(), m_dummy.get(), m_dummy.get()};
    for (int i = 0; i < payload.planeCount; ++i) {
        const PlaneData &data = payload.planes[i];
        if (!m_rhi->isTextureFormatSupported(data.format)) {
            qCWarning(lcInputTextures) << "texture format unsupported" << data.format;
            return false;
        }
        entry.planes[i].reset(m_rhi->newTexture(data.format, data.size));
        if (!entry.planes[i]->create()) {
            entry.planes[i].reset();
            return false;
        }
        bound[i] = entry.planes[i].get();
    }
    entry.output.reset(m_rhi->newTexture(QRhiTexture::RGBA16F, payload.size, 1, QRhiTexture::UsedWithLoadStore));
    entry.params.reset(m_rhi->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(ConvertParams)));
    if (!entry.output->create() || !entry.params->create()) {
        entry.output.reset();
        entry.params.reset();
        return false;
    }
    entry.srb = buildBindings(entry.output.get(), bound, entry.params.get());
    if (!entry.srb) {
        entry.output.reset();
        return false;
    }
    entry.format = payload.format;
    entry.size = payload.size;
    return true;
}

void InputTextureCache::upload(Entry &entry, const Payload &payload, QRhiResourceUpdateBatch &batch) const {
    for (int i = 0; i < payload.planeCount; ++i) {
        QRhiTextureSubresourceUploadDescription sub(payload.planes[i].bytes);
        sub.setDataStride(static_cast<quint32>(payload.planes[i].stride));
        batch.uploadTexture(entry.planes[i].get(), QRhiTextureUploadDescription{{0, 0, sub}});
    }

    // 8bit: コード値 = 正規化値 * 255、リミテッドレンジ Y 16..235 / C 16..240。
    // P010: 上位 10bit 格納のため コード値 = 正規化値 * 65535 / 64、Y 64..940 / C 64..960。
    ConvertParams params{
        .width = payload.size.width(),
        .height = payload.size.height(),
        .mode = static_cast<qint32>(payload.format),
        .premultiplied = payload.premultiplied ? 1 : 0,
        .codeScale = 255.0F,
        .lumaMin = 16.0F,
        .lumaRange = 219.0F,
        .chromaMid = 128.0F,
        .chromaRange = 224.0F,
        .matrix709 = payload.size.height() >= kHighDefinitionHeight ? 1.0F : 0.0F,
        .unused0 = 0.0F,
        .unused1 = 0.0F,
    };
    if (payload.format == Format::P010) {
        params.codeScale = 65535.0F / 64.0F;
        params.lumaMin = 64.0F;
        params.lumaRange = 876.0F;
        params.chromaMid = 512.0F;
        params.chromaRange = 896.0F;
    }
    batch.updateDynamicBuffer(entry.params.get(), 0, sizeof(ConvertParams), &params);
}

void InputTextureCache::update(QRhiCommandBuffer *cb, std::span<const ClipSnapshot> clips, const Core::VideoFrameStore *store) {
    if (!m_pipeline) {
        return;
    }
    std::unordered_set<int> active;
    for (const ClipSnapshot &clip : clips) {
        if (clip.kind != ClipKind::Other) {
            active.insert(clip.id);
        }
    }
    m_epoch += std::erase_if(m_entries, [&active](const auto &item) -> bool { return !active.contains(item.first); });

    QRhiResourceUpdateBatch *batch = m_rhi->nextResourceUpdateBatch();
    std::vector<Entry *> pending;
    for (const ClipSnapshot &clip : clips) {
        if (clip.kind == ClipKind::Other) {
            continue;
        }
        Entry &entry = m_entries[clip.id];
        quint64 generation = entry.generation;
        const std::optional<Payload> payload = loadPayload(clip, entry, store, generation);
        if (!payload || !ensureResources(entry, *payload)) {
            continue;
        }
        upload(entry, *payload, *batch);
        entry.generation = generation;
        entry.valid = true;
        if (clip.kind == ClipKind::Text) {
            entry.text = clip.text;
        }
        pending.push_back(&entry);
    }
    if (pending.empty()) {
        batch->release();
        return;
    }

    if (!m_dummyUploaded) {
        batch->uploadTexture(m_dummy.get(), QRhiTextureUploadDescription{{0, 0, QRhiTextureSubresourceUploadDescription(QByteArray(4, '\0'))}});
        m_dummyUploaded = true;
    }
    cb->beginComputePass(batch);
    cb->setComputePipeline(m_pipeline.get());
    for (const Entry *entry : pending) {
        cb->setShaderResources(entry->srb.get());
        cb->dispatch(groupCount(entry->size.width()), groupCount(entry->size.height()), 1);
    }
    cb->endComputePass();
}

} // namespace zexium::UI
