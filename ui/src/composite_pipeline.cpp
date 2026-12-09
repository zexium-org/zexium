#include "composite_pipeline.hpp"
#include "input_texture_cache.hpp"
#include "shader_loader.hpp"
#include <QLoggingCategory>
#include <QMatrix4x4>
#include <QVector4D>
#include <algorithm>
#include <utility>

using namespace Qt::StringLiterals;

namespace zexium::UI {

Q_LOGGING_CATEGORY(lcCompositePipeline, "zexium.composite.pipeline")

namespace {

constexpr int kInitialSlots = 64;
constexpr int kSlotsPerItem = 2; // [0]: 本描画 / [1]: マスク描画
constexpr int kVertexCount = 3;
constexpr int kVertexFloats = 4;
constexpr int kLayerBindingUniform = 0;
constexpr int kBindingBackground = 1;
constexpr int kBindingLayer = 2;
constexpr int kBindingMask = 3;
constexpr int kOutputBindingUniform = 0;
constexpr int kOutputBindingTexture = 1;
constexpr float kByteMax = 255.0F;

const QColor kTransparent{0, 0, 0, 0};

/// std140 と 1:1 対応。composite_layer.frag の Params ブロックと同期させること。
struct alignas(16) LayerParams {
    std::array<float, 4> row0;
    std::array<float, 4> row1;
    std::array<float, 4> row2;
    std::array<float, 4> misc;
    std::array<qint32, 4> flags;
};
static_assert(sizeof(LayerParams) == 80);

auto makeParams(const DrawItem &item, float opacity, int blendMode, bool useMask, bool ignoreBackground) -> LayerParams {
    const Homography &h = item.screenToTexture;
    return {
        .row0 = {h[0], h[1], h[2], 0.0F},
        .row1 = {h[3], h[4], h[5], 0.0F},
        .row2 = {h[6], h[7], h[8], 0.0F},
        .misc = {opacity, 0.0F, 0.0F, 0.0F},
        .flags = {blendMode, useMask ? 1 : 0, ignoreBackground ? 1 : 0, 0},
    };
}

/// 全画面三角形。xy はクリップ空間補正済み、zw はテクスチャ UV（左上原点）。
auto fullscreenTriangle(const QRhi &rhi) -> std::array<float, kVertexCount * kVertexFloats> {
    constexpr std::array<std::array<float, 4>, kVertexCount> corners{{{-1.0F, -1.0F, 0.0F, 1.0F}, {3.0F, -1.0F, 2.0F, 1.0F}, {-1.0F, 3.0F, 0.0F, -1.0F}}};
    const QMatrix4x4 correction = rhi.clipSpaceCorrMatrix();
    std::array<float, kVertexCount * kVertexFloats> data{};
    for (size_t i = 0; i < corners.size(); ++i) {
        const QVector4D position = correction.map(QVector4D(corners[i][0], corners[i][1], 0.0F, 1.0F));
        data[(i * kVertexFloats) + 0] = position.x();
        data[(i * kVertexFloats) + 1] = position.y();
        data[(i * kVertexFloats) + 2] = corners[i][2];
        data[(i * kVertexFloats) + 3] = corners[i][3];
    }
    return data;
}

auto fullscreenLayout() -> QRhiVertexInputLayout {
    QRhiVertexInputLayout layout;
    layout.setBindings({QRhiVertexInputBinding(kVertexFloats * sizeof(float))});
    layout.setAttributes({QRhiVertexInputAttribute(0, 0, QRhiVertexInputAttribute::Float2, 0), QRhiVertexInputAttribute(0, 1, QRhiVertexInputAttribute::Float2, 2 * sizeof(float))});
    return layout;
}

} // namespace

CompositePipeline::CompositePipeline(QRhi *rhi) : m_rhi(rhi) {
    const auto vertex = loadCommonShader("composite_quad.vert"_L1);
    const auto layer = loadCommonShader("composite_layer.frag"_L1);
    const auto output = loadCommonShader("composite_output.frag"_L1);
    if (!vertex || !layer || !output || !rhi->isTextureFormatSupported(QRhiTexture::RGBA16F, QRhiTexture::RenderTarget)) {
        qCWarning(lcCompositePipeline) << "composite pipeline unavailable";
        return;
    }
    m_vertexShader = *vertex;
    m_layerShader = *layer;
    m_outputShader = *output;

    m_sampler.reset(rhi->newSampler(QRhiSampler::Linear, QRhiSampler::Linear, QRhiSampler::None, QRhiSampler::ClampToEdge, QRhiSampler::ClampToEdge));
    m_vertices.reset(rhi->newBuffer(QRhiBuffer::Immutable, QRhiBuffer::VertexBuffer, kVertexCount * kVertexFloats * sizeof(float)));
    m_outputParams.reset(rhi->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, 4 * sizeof(float)));
    const int alignment = rhi->ubufAlignment();
    m_slotStride = static_cast<int>((sizeof(LayerParams) + alignment - 1) / alignment * alignment);
    m_shadersReady = m_sampler->create() && m_vertices->create() && m_outputParams->create();
}

CompositePipeline::~CompositePipeline() = default;

auto CompositePipeline::slotOffset(int slot) const -> quint32 { return static_cast<quint32>(slot) * static_cast<quint32>(m_slotStride); }

void CompositePipeline::releaseTargets() {
    m_ready = false;
    m_layerPipeline.reset();
    m_outputPipeline.reset();
    m_layerBindings.clear();
    for (auto &bindings : m_outputBindings) {
        bindings.reset();
    }
    for (auto &target : m_targets) {
        target.reset();
    }
    m_targetPass.reset();
    for (auto &texture : m_textures) {
        texture.reset();
    }
    m_size = QSize();
}

void CompositePipeline::releaseOutput() { m_outputPipeline.reset(); }

auto CompositePipeline::ensureTargets(QSize size) -> bool {
    if (m_targets[0] && m_size == size) {
        return true;
    }
    releaseTargets();
    for (size_t i = 0; i < m_textures.size(); ++i) {
        m_textures[i].reset(m_rhi->newTexture(QRhiTexture::RGBA16F, size, 1, QRhiTexture::RenderTarget));
        if (!m_textures[i]->create()) {
            releaseTargets();
            return false;
        }
        m_targets[i].reset(m_rhi->newTextureRenderTarget(QRhiTextureRenderTargetDescription(QRhiColorAttachment(m_textures[i].get()))));
        if (i == 0) {
            m_targetPass.reset(m_targets[0]->newCompatibleRenderPassDescriptor());
            if (!m_targetPass->create()) {
                releaseTargets();
                return false;
            }
        }
        m_targets[i]->setRenderPassDescriptor(m_targetPass.get());
        if (!m_targets[i]->create()) {
            releaseTargets();
            return false;
        }
    }
    for (size_t i = 0; i < m_outputBindings.size(); ++i) {
        auto bindings = std::unique_ptr<QRhiShaderResourceBindings>(m_rhi->newShaderResourceBindings());
        bindings->setBindings({QRhiShaderResourceBinding::uniformBuffer(kOutputBindingUniform, QRhiShaderResourceBinding::FragmentStage, m_outputParams.get()),
                               QRhiShaderResourceBinding::sampledTexture(kOutputBindingTexture, QRhiShaderResourceBinding::FragmentStage, m_textures[i].get(), m_sampler.get())});
        if (!bindings->create()) {
            releaseTargets();
            return false;
        }
        m_outputBindings[i] = std::move(bindings);
    }
    m_size = size;
    return true;
}

auto CompositePipeline::ensureLayerSlots(int slots) -> bool {
    if (m_layerParams && slots <= m_layerSlots) {
        return true;
    }
    const int grown = std::max({slots, m_layerSlots * 2, kInitialSlots});
    m_layerPipeline.reset();
    m_layerBindings.clear();
    m_layerParams.reset(m_rhi->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, static_cast<quint32>(grown) * static_cast<quint32>(m_slotStride)));
    if (!m_layerParams->create()) {
        m_layerParams.reset();
        m_layerSlots = 0;
        return false;
    }
    m_layerSlots = grown;
    return true;
}

auto CompositePipeline::layerBindings(QRhiTexture *background, QRhiTexture *layer, QRhiTexture *mask) -> QRhiShaderResourceBindings * {
    const BindingsKey key{background, layer, mask};
    if (const auto it = m_layerBindings.find(key); it != m_layerBindings.end()) {
        return it->second.get();
    }
    auto bindings = std::unique_ptr<QRhiShaderResourceBindings>(m_rhi->newShaderResourceBindings());
    constexpr auto stage = QRhiShaderResourceBinding::FragmentStage;
    bindings->setBindings({QRhiShaderResourceBinding::uniformBufferWithDynamicOffset(kLayerBindingUniform, stage, m_layerParams.get(), sizeof(LayerParams)),
                           QRhiShaderResourceBinding::sampledTexture(kBindingBackground, stage, background, m_sampler.get()), QRhiShaderResourceBinding::sampledTexture(kBindingLayer, stage, layer, m_sampler.get()),
                           QRhiShaderResourceBinding::sampledTexture(kBindingMask, stage, mask, m_sampler.get())});
    if (!bindings->create()) {
        qCWarning(lcCompositePipeline) << "layer bindings creation failed";
        return nullptr;
    }
    return m_layerBindings.emplace(key, std::move(bindings)).first->second.get();
}

auto CompositePipeline::ensureLayerPipeline() -> bool {
    if (m_layerPipeline) {
        return true;
    }
    QRhiTexture *any = m_textures[0].get();
    QRhiShaderResourceBindings *bindings = layerBindings(any, any, any);
    if (bindings == nullptr) {
        return false;
    }
    auto pipeline = std::unique_ptr<QRhiGraphicsPipeline>(m_rhi->newGraphicsPipeline());
    pipeline->setShaderStages({{QRhiShaderStage::Vertex, m_vertexShader}, {QRhiShaderStage::Fragment, m_layerShader}});
    pipeline->setVertexInputLayout(fullscreenLayout());
    pipeline->setShaderResourceBindings(bindings);
    pipeline->setRenderPassDescriptor(m_targetPass.get());
    if (!pipeline->create()) {
        qCWarning(lcCompositePipeline) << "layer pipeline creation failed";
        return false;
    }
    m_layerPipeline = std::move(pipeline);
    return true;
}

auto CompositePipeline::ensureOutputPipeline(QRhiRenderTarget *target) -> bool {
    if (m_outputPipeline) {
        return true;
    }
    auto pipeline = std::unique_ptr<QRhiGraphicsPipeline>(m_rhi->newGraphicsPipeline());
    pipeline->setShaderStages({{QRhiShaderStage::Vertex, m_vertexShader}, {QRhiShaderStage::Fragment, m_outputShader}});
    pipeline->setVertexInputLayout(fullscreenLayout());
    pipeline->setShaderResourceBindings(m_outputBindings[0].get());
    pipeline->setSampleCount(target->sampleCount());
    pipeline->setRenderPassDescriptor(target->renderPassDescriptor());
    if (!pipeline->create()) {
        qCWarning(lcCompositePipeline) << "output pipeline creation failed";
        return false;
    }
    m_outputPipeline = std::move(pipeline);
    return true;
}

void CompositePipeline::drawLayer(QRhiCommandBuffer *cb, QRhiTextureRenderTarget *target, QRhiShaderResourceBindings *bindings, int slot) {
    cb->beginPass(target, kTransparent, QRhiDepthStencilClearValue());
    cb->setGraphicsPipeline(m_layerPipeline.get());
    cb->setViewport(QRhiViewport(0, 0, static_cast<float>(m_size.width()), static_cast<float>(m_size.height())));
    const QRhiCommandBuffer::DynamicOffset offset{kLayerBindingUniform, slotOffset(slot)};
    cb->setShaderResources(bindings, 1, &offset);
    const QRhiCommandBuffer::VertexInput input{m_vertices.get(), 0};
    cb->setVertexInput(0, 1, &input);
    cb->draw(kVertexCount);
    cb->endPass();
}

void CompositePipeline::composite(QRhiCommandBuffer *cb, QSize size, std::span<const DrawItem> items, const InputTextureCache &inputs) {
    m_ready = false;
    if (!m_shadersReady || size.isEmpty() || !ensureTargets(size) || !ensureLayerSlots(static_cast<int>(items.size()) * kSlotsPerItem)) {
        return;
    }
    if (inputs.epoch() != m_inputEpoch) {
        m_inputEpoch = inputs.epoch();
        m_layerBindings.clear();
        m_layerPipeline.reset();
    }
    if (!ensureLayerPipeline()) {
        return;
    }

    QRhiResourceUpdateBatch *batch = m_rhi->nextResourceUpdateBatch();
    if (!m_verticesUploaded) {
        const auto vertices = fullscreenTriangle(*m_rhi);
        batch->uploadStaticBuffer(m_vertices.get(), 0, sizeof(vertices), vertices.data());
        m_verticesUploaded = true;
    }
    for (size_t i = 0; i < items.size(); ++i) {
        const DrawItem &item = items[i];
        const bool masked = item.maskIndex >= 0;
        const LayerParams main = makeParams(item, item.opacity, item.blendMode, masked, false);
        batch->updateDynamicBuffer(m_layerParams.get(), static_cast<quint32>(slotOffset(static_cast<int>(i) * kSlotsPerItem)), sizeof(main), &main);
        if (masked) {
            const LayerParams mask = makeParams(items[static_cast<size_t>(item.maskIndex)], 1.0F, 0, false, true);
            batch->updateDynamicBuffer(m_layerParams.get(), static_cast<quint32>(slotOffset((static_cast<int>(i) * kSlotsPerItem) + 1)), sizeof(mask), &mask);
        }
    }

    // 先頭パスで全画面を透明クリアし、パラメータ更新を同パスへ載せる。
    cb->beginPass(m_targets[0].get(), kTransparent, QRhiDepthStencilClearValue(), batch);
    cb->endPass();

    int source = 0;
    for (size_t i = 0; i < items.size(); ++i) {
        const DrawItem &item = items[i];
        QRhiTexture *layer = inputs.linearTexture(item.clipId);
        if (layer == nullptr) {
            continue;
        }
        const auto dest = static_cast<size_t>(1 - source);
        QRhiTexture *background = m_textures[static_cast<size_t>(source)].get();

        QRhiTexture *mask = background; // 未使用時は描画先ではないテクスチャを束縛する
        if (item.maskIndex >= 0) {
            QRhiTexture *maskLayer = inputs.linearTexture(items[static_cast<size_t>(item.maskIndex)].clipId);
            QRhiShaderResourceBindings *maskBindings = maskLayer != nullptr ? layerBindings(background, maskLayer, background) : nullptr;
            if (maskBindings != nullptr) {
                drawLayer(cb, m_targets[2].get(), maskBindings, (static_cast<int>(i) * kSlotsPerItem) + 1);
                mask = m_textures[2].get();
            }
        }
        QRhiShaderResourceBindings *bindings = layerBindings(background, layer, mask);
        if (bindings == nullptr) {
            continue;
        }
        drawLayer(cb, m_targets[dest].get(), bindings, static_cast<int>(i) * kSlotsPerItem);
        source = static_cast<int>(dest);
    }
    m_current = source;
    m_ready = true;
}

void CompositePipeline::present(QRhiCommandBuffer *cb, QRhiRenderTarget *target, const QColor &background, const QRhiDepthStencilClearValue &depthStencilClear) {
    const bool ready = std::exchange(m_ready, false);
    if (!ready || !ensureOutputPipeline(target)) {
        cb->beginPass(target, background, depthStencilClear);
        cb->endPass();
        return;
    }
    QRhiResourceUpdateBatch *batch = m_rhi->nextResourceUpdateBatch();
    const std::array<float, 4> color{static_cast<float>(background.red()) / kByteMax, static_cast<float>(background.green()) / kByteMax, static_cast<float>(background.blue()) / kByteMax, 1.0F};
    batch->updateDynamicBuffer(m_outputParams.get(), 0, sizeof(color), color.data());

    const QSize pixels = target->pixelSize();
    cb->beginPass(target, background, depthStencilClear, batch);
    cb->setGraphicsPipeline(m_outputPipeline.get());
    cb->setViewport(QRhiViewport(0, 0, static_cast<float>(pixels.width()), static_cast<float>(pixels.height())));
    cb->setShaderResources(m_outputBindings[static_cast<size_t>(m_current)].get());
    const QRhiCommandBuffer::VertexInput input{m_vertices.get(), 0};
    cb->setVertexInput(0, 1, &input);
    cb->draw(kVertexCount);
    cb->endPass();
}

} // namespace zexium::UI
