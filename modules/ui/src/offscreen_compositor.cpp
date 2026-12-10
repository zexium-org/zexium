#include <QLoggingCategory>
#include <QVulkanInstance>
#include <rhi/qrhi_platform.h>
#include <zexium/ui/composite_pipeline.hpp>
#include <zexium/ui/composite_plan.hpp>
#include <zexium/ui/input_texture_cache.hpp>
#include <zexium/ui/offscreen_compositor.hpp>

namespace zexium::UI {

Q_LOGGING_CATEGORY(lcOffscreen, "zexium.composite.offscreen")

namespace {

const QColor kBackground{0x0a, 0x0a, 0x0a};
const QRhiDepthStencilClearValue kDepthStencilClear{1.0F, 0};
constexpr int kBytesPerPixel = 4;

} // namespace

OffscreenCompositor::OffscreenCompositor() = default;

OffscreenCompositor::~OffscreenCompositor() = default;

auto OffscreenCompositor::create() -> std::unique_ptr<OffscreenCompositor> {
    std::unique_ptr<OffscreenCompositor> compositor(new OffscreenCompositor);
    if (!compositor->initialize()) {
        return nullptr;
    }
    return compositor;
}

auto OffscreenCompositor::initialize() -> bool {
#if defined(Q_OS_WIN)
    QRhiD3D11InitParams params;
    m_rhi.reset(QRhi::create(QRhi::D3D11, &params));
#elif defined(Q_OS_MACOS)
    QRhiMetalInitParams params;
    m_rhi.reset(QRhi::create(QRhi::Metal, &params));
#else
    m_instance = std::make_unique<QVulkanInstance>();
    if (!m_instance->create()) {
        qCWarning(lcOffscreen) << "Vulkan instance creation failed" << m_instance->errorCode();
        return false;
    }
    QRhiVulkanInitParams params;
    params.inst = m_instance.get();
    m_rhi.reset(QRhi::create(QRhi::Vulkan, &params));
#endif
    if (!m_rhi) {
        qCWarning(lcOffscreen) << "QRhi creation failed";
        return false;
    }
    m_inputs = std::make_unique<InputTextureCache>(m_rhi.get());
    m_pipeline = std::make_unique<CompositePipeline>(m_rhi.get());
    if (!m_inputs->isAvailable() || !m_pipeline->isAvailable()) {
        qCWarning(lcOffscreen) << "composite resources unavailable";
        return false;
    }
    return true;
}

auto OffscreenCompositor::ensureOutput(QSize size) -> bool {
    if (m_outputTexture && m_outputTexture->pixelSize() == size) {
        return true;
    }
    m_pipeline->releaseOutput();
    m_outputTarget.reset();
    m_outputPass.reset();
    m_outputTexture.reset(m_rhi->newTexture(QRhiTexture::RGBA8, size, 1, QRhiTexture::RenderTarget | QRhiTexture::UsedAsTransferSource));
    if (!m_outputTexture->create()) {
        m_outputTexture.reset();
        return false;
    }
    m_outputTarget.reset(m_rhi->newTextureRenderTarget(QRhiTextureRenderTargetDescription(QRhiColorAttachment(m_outputTexture.get()))));
    m_outputPass.reset(m_outputTarget->newCompatibleRenderPassDescriptor());
    m_outputTarget->setRenderPassDescriptor(m_outputPass.get());
    return m_outputTarget->create();
}

auto OffscreenCompositor::render(const CompositeSnapshot &snapshot, const Core::VideoFrameStore *store, QSize output) -> std::optional<QImage> {
    if (output.isEmpty() || snapshot.width <= 0 || snapshot.height <= 0 || !ensureOutput(output)) {
        return std::nullopt;
    }
    QRhiCommandBuffer *cb = nullptr;
    if (m_rhi->beginOffscreenFrame(&cb) != QRhi::FrameOpSuccess) {
        return std::nullopt;
    }
    m_inputs->update(cb, snapshot.clips, store);
    const std::vector<DrawItem> items = buildDrawList(snapshot, [this](int clipId) -> QSize { return m_inputs->textureSize(clipId); });
    m_pipeline->composite(cb, QSize(snapshot.width, snapshot.height), items, *m_inputs);
    m_pipeline->present(cb, m_outputTarget.get(), kBackground, kDepthStencilClear);

    QRhiReadbackResult readback;
    QRhiResourceUpdateBatch *batch = m_rhi->nextResourceUpdateBatch();
    batch->readBackTexture(QRhiReadbackDescription(m_outputTexture.get()), &readback);
    cb->resourceUpdate(batch);
    m_rhi->endOffscreenFrame();

    const qsizetype expected = static_cast<qsizetype>(output.width()) * output.height() * kBytesPerPixel;
    if (readback.pixelSize != output || readback.data.size() < expected) {
        return std::nullopt;
    }
    QImage image(reinterpret_cast<const uchar *>(readback.data.constData()), output.width(), output.height(), QImage::Format_RGBA8888);
    QImage owned = image.copy();
    if (m_rhi->isYUpInFramebuffer()) {
        owned = owned.flipped(Qt::Vertical);
    }
    return owned;
}

} // namespace zexium::UI
