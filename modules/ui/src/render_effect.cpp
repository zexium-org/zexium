#include <zexium/ui/render_effect.hpp>
#include <zexium/ui/fullscreen_triangle.hpp>
#include <zexium/ui/shader_loader.hpp>
#include <QLoggingCategory>
#include <algorithm>
#include <cmath>
#include <cstring>

using namespace Qt::StringLiterals;

namespace zexium::UI {

Q_LOGGING_CATEGORY(lcEffectChain, "zexium.composite.effects")

namespace {

constexpr int kBlockCapacity = 256;
constexpr int kMaxPasses = 512;
constexpr int kGraphicsParamsBinding = 0;
constexpr int kComputeParamsBinding = 2;
constexpr int kSourceBinding = 1;
constexpr int kStorageBinding = 0;
constexpr int kComputeGroupSize = 8;
constexpr int kMatrixFloats = 16;

const QColor kTransparent{0, 0, 0, 0};

struct ShaderSource {
    QLatin1StringView name;
    bool compute;
};

/// EffectKind の宣言順と 1:1 対応する。
constexpr std::array<ShaderSource, kEffectKindCount> kShaderSources{{
    {"borderblur.frag"_L1, false},
    {"chromatic_aberration.frag"_L1, false},
    {"clipping.frag"_L1, false},
    {"colorcorrection.frag"_L1, false},
    {"diagonal_clipping.frag"_L1, false},
    {"diffuse_light.frag"_L1, false},
    {"directionalblur.frag"_L1, false},
    {"drop_shadow.frag"_L1, false},
    {"image_loop.frag"_L1, false},
    {"lensblur.frag"_L1, false},
    {"mosaic.frag"_L1, false},
    {"motionblur.frag"_L1, false},
    {"pixelsorter.comp"_L1, true},
    {"radialblur.frag"_L1, false},
    {"vibration.frag"_L1, false},
}};

auto groupCount(int pixels) -> int { return (pixels + kComputeGroupSize - 1) / kComputeGroupSize; }

/// 契約: [offset, offset + 4 * components) が bytes の範囲内、components は 1..4。範囲外は何も書かない。
/// 安全性: value は 4 要素の std::array<float> のため、components <= 4 の読み取り元は常に範囲内。
///         書き込み先は上記検査で QByteArray の確保済み領域内に限定される。整数メンバーは qint32 へ変換してから複製する。
void storeUniform(QByteArray &bytes, int offset, int components, bool isInteger, const std::array<float, 4> &value) {
    const auto byteCount = static_cast<qsizetype>(components) * static_cast<qsizetype>(sizeof(float));
    if (components <= 0 || components > 4 || offset < 0 || offset + byteCount > bytes.size()) {
        return;
    }
    char *destination = bytes.data() + offset;
    if (isInteger) {
        const auto integer = static_cast<qint32>(std::lround(value[0]));
        std::memcpy(destination, &integer, sizeof(integer));
        return;
    }
    std::memcpy(destination, value.data(), static_cast<size_t>(byteCount));
}

/// 契約: offset + 64 <= bytes.size() のときのみ、単位行列（列優先でも同一）を書き込む。
void storeIdentity(QByteArray &bytes, int offset) {
    constexpr auto byteCount = static_cast<qsizetype>(kMatrixFloats * sizeof(float));
    if (offset < 0 || offset + byteCount > bytes.size()) {
        return;
    }
    constexpr std::array<float, kMatrixFloats> identity{1.0F, 0.0F, 0.0F, 0.0F, 0.0F, 1.0F, 0.0F, 0.0F, 0.0F, 0.0F, 1.0F, 0.0F, 0.0F, 0.0F, 0.0F, 1.0F};
    std::memcpy(bytes.data() + offset, identity.data(), static_cast<size_t>(byteCount));
}

} // namespace

EffectChain::EffectChain(QRhi *rhi, Fullscreen fullscreen) : m_rhi(rhi), m_fullscreen(std::move(fullscreen)) {
    if (m_fullscreen.vertices == nullptr || m_fullscreen.sampler == nullptr || !rhi->isTextureFormatSupported(QRhiTexture::RGBA16F, QRhiTexture::RenderTarget)) {
        return;
    }
    m_computeSupported = rhi->isFeatureSupported(QRhi::Compute) && rhi->isTextureFormatSupported(QRhiTexture::RGBA16F, QRhiTexture::UsedWithLoadStore);
    const int alignment = rhi->ubufAlignment();
    m_slotStride = (kBlockCapacity + alignment - 1) / alignment * alignment;
    m_params.reset(rhi->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, static_cast<quint32>(kMaxPasses) * static_cast<quint32>(m_slotStride)));
    if (!m_params->create()) {
        qCWarning(lcEffectChain) << "parameter buffer creation failed";
        m_params.reset();
    }
}

EffectChain::~EffectChain() = default;

void EffectChain::releaseBindings() {
    m_passes.clear();
    m_bindings.clear();
    for (ShaderEntry &entry : m_shaders) {
        entry.graphics.reset();
        entry.computePipeline.reset();
    }
}

void EffectChain::invalidate() { releaseBindings(); }

void EffectChain::beginFrame() {
    const bool anyUnused = std::ranges::any_of(m_targets, [](const auto &item) -> bool { return !item.second.used; });
    if (anyUnused || !m_retired.empty()) {
        releaseBindings();
        m_retired.clear();
        std::erase_if(m_targets, [](const auto &item) -> bool { return !item.second.used; });
    }
    m_passes.clear();
    for (auto &item : m_targets) {
        item.second.used = false;
    }
}

auto EffectChain::shaderFor(EffectKind kind) -> ShaderEntry * {
    ShaderEntry &entry = m_shaders[static_cast<size_t>(kind)];
    if (entry.attempted) {
        return entry.shader.isValid() ? &entry : nullptr;
    }
    entry.attempted = true;
    const ShaderSource &source = kShaderSources[static_cast<size_t>(kind)];
    if (source.compute && !m_computeSupported) {
        qCWarning(lcEffectChain) << "compute effect unsupported" << source.name;
        return nullptr;
    }
    const std::optional<QShader> shader = loadEffectShader(source.name);
    if (!shader) {
        return nullptr;
    }
    const QList<QShaderDescription::UniformBlock> blocks = shader->description().uniformBlocks();
    if (blocks.isEmpty() || blocks.constFirst().size > kBlockCapacity) {
        qCWarning(lcEffectChain) << "unsupported uniform block" << source.name;
        return nullptr;
    }
    UniformLayout layout{.size = blocks.constFirst().size};
    for (const QShaderDescription::BlockVariable &member : blocks.constFirst().members) {
        UniformMember entryMember{.name = member.name, .offset = member.offset, .size = member.size};
        switch (member.type) {
        case QShaderDescription::Float:
            entryMember.components = 1;
            break;
        case QShaderDescription::Vec2:
            entryMember.components = 2;
            break;
        case QShaderDescription::Vec3:
            entryMember.components = 3;
            break;
        case QShaderDescription::Vec4:
            entryMember.components = 4;
            break;
        case QShaderDescription::Int:
            entryMember.components = 1;
            entryMember.isInteger = true;
            break;
        case QShaderDescription::Mat4:
            entryMember.isMatrix = true;
            break;
        default:
            break;
        }
        layout.members.push_back(std::move(entryMember));
    }
    entry.shader = *shader;
    entry.layout = std::move(layout);
    entry.compute = source.compute;
    return &entry;
}

auto EffectChain::ensureTargets(int clipId, QSize size) -> Targets * {
    Targets &targets = m_targets[clipId];
    if (targets.textures[0] && targets.size == size) {
        targets.used = true;
        return &targets;
    }
    if (targets.textures[0]) {
        m_retired.push_back(std::move(targets));
        targets = Targets{};
    }
    const QRhiTexture::Flags flags = m_computeSupported ? (QRhiTexture::RenderTarget | QRhiTexture::UsedWithLoadStore) : QRhiTexture::RenderTarget;
    for (size_t i = 0; i < targets.textures.size(); ++i) {
        targets.textures[i].reset(m_rhi->newTexture(QRhiTexture::RGBA16F, size, 1, flags));
        if (!targets.textures[i]->create()) {
            m_targets.erase(clipId);
            return nullptr;
        }
        targets.targets[i].reset(m_rhi->newTextureRenderTarget(QRhiTextureRenderTargetDescription(QRhiColorAttachment(targets.textures[i].get()))));
        if (!m_renderPass) {
            m_renderPass.reset(targets.targets[i]->newCompatibleRenderPassDescriptor());
        }
        targets.targets[i]->setRenderPassDescriptor(m_renderPass.get());
        if (!targets.targets[i]->create()) {
            m_targets.erase(clipId);
            return nullptr;
        }
    }
    targets.size = size;
    targets.used = true;
    return &targets;
}

auto EffectChain::bindingsFor(EffectKind kind, const ShaderEntry &entry, QRhiTexture *input, QRhiTexture *output) -> QRhiShaderResourceBindings * {
    const BindingsKey key{static_cast<int>(kind), input, entry.compute ? output : nullptr};
    if (const auto it = m_bindings.find(key); it != m_bindings.end()) {
        return it->second.get();
    }
    auto bindings = std::unique_ptr<QRhiShaderResourceBindings>(m_rhi->newShaderResourceBindings());
    if (entry.compute) {
        constexpr auto stage = QRhiShaderResourceBinding::ComputeStage;
        bindings->setBindings({QRhiShaderResourceBinding::imageLoadStore(kStorageBinding, stage, output, 0), QRhiShaderResourceBinding::sampledTexture(kSourceBinding, stage, input, m_fullscreen.sampler),
                               QRhiShaderResourceBinding::uniformBufferWithDynamicOffset(kComputeParamsBinding, stage, m_params.get(), kBlockCapacity)});
    } else {
        constexpr auto stage = QRhiShaderResourceBinding::FragmentStage;
        bindings->setBindings({QRhiShaderResourceBinding::uniformBufferWithDynamicOffset(kGraphicsParamsBinding, stage, m_params.get(), kBlockCapacity), QRhiShaderResourceBinding::sampledTexture(kSourceBinding, stage, input, m_fullscreen.sampler)});
    }
    if (!bindings->create()) {
        qCWarning(lcEffectChain) << "effect bindings creation failed";
        return nullptr;
    }
    return m_bindings.emplace(key, std::move(bindings)).first->second.get();
}

auto EffectChain::ensurePipeline(ShaderEntry &entry, QRhiShaderResourceBindings *bindings) -> bool {
    if (entry.compute) {
        if (entry.computePipeline) {
            return true;
        }
        auto pipeline = std::unique_ptr<QRhiComputePipeline>(m_rhi->newComputePipeline());
        pipeline->setShaderStage({QRhiShaderStage::Compute, entry.shader});
        pipeline->setShaderResourceBindings(bindings);
        if (!pipeline->create()) {
            qCWarning(lcEffectChain) << "compute effect pipeline creation failed";
            return false;
        }
        entry.computePipeline = std::move(pipeline);
        return true;
    }
    if (entry.graphics) {
        return true;
    }
    auto pipeline = std::unique_ptr<QRhiGraphicsPipeline>(m_rhi->newGraphicsPipeline());
    pipeline->setShaderStages({{QRhiShaderStage::Vertex, m_fullscreen.vertexShader}, {QRhiShaderStage::Fragment, entry.shader}});
    pipeline->setVertexInputLayout(fullscreenVertexLayout());
    pipeline->setShaderResourceBindings(bindings);
    pipeline->setRenderPassDescriptor(m_renderPass.get());
    if (!pipeline->create()) {
        qCWarning(lcEffectChain) << "effect pipeline creation failed";
        return false;
    }
    entry.graphics = std::move(pipeline);
    return true;
}

auto EffectChain::pack(const ShaderEntry &entry, const EffectSnapshot &effect, QSize size) const -> QByteArray {
    QByteArray bytes(entry.layout.size, '\0');
    for (const UniformMember &member : entry.layout.members) {
        if (member.isMatrix) {
            storeIdentity(bytes, member.offset);
            continue;
        }
        std::array<float, 4> value{};
        if (member.name == "qt_Opacity"_L1) {
            value[0] = 1.0F;
        } else if (member.name == "targetWidth"_L1) {
            value[0] = static_cast<float>(size.width());
        } else if (member.name == "targetHeight"_L1) {
            value[0] = static_cast<float>(size.height());
        } else if (const auto it = std::ranges::find(effect.uniforms, member.name, &UniformValue::name); it != effect.uniforms.cend()) {
            value = it->value;
        }
        storeUniform(bytes, member.offset, member.components, member.isInteger, value);
    }
    return bytes;
}

auto EffectChain::plan(QRhiResourceUpdateBatch &batch, int clipId, QSize size, QRhiTexture *input, std::span<const EffectSnapshot> effects) -> QRhiTexture * {
    if (effects.empty() || input == nullptr || !isAvailable()) {
        return input;
    }
    Targets *targets = ensureTargets(clipId, size);
    if (targets == nullptr) {
        return input;
    }
    QRhiTexture *current = input;
    for (const EffectSnapshot &effect : effects) {
        if (m_passes.size() >= static_cast<size_t>(kMaxPasses)) {
            break;
        }
        ShaderEntry *entry = shaderFor(effect.kind);
        if (entry == nullptr) {
            continue;
        }
        const size_t destination = current == targets->textures[0].get() ? 1 : 0;
        QRhiTexture *output = targets->textures[destination].get();
        QRhiShaderResourceBindings *bindings = bindingsFor(effect.kind, *entry, current, output);
        if (bindings == nullptr || !ensurePipeline(*entry, bindings)) {
            continue;
        }
        const auto offset = static_cast<quint32>(m_passes.size()) * static_cast<quint32>(m_slotStride);
        const QByteArray data = pack(*entry, effect, size);
        batch.updateDynamicBuffer(m_params.get(), offset, static_cast<quint32>(data.size()), data.constData());
        m_passes.push_back({.entry = entry, .bindings = bindings, .target = targets->targets[destination].get(), .size = size, .dynamicOffset = offset});
        current = output;
    }
    return current;
}

void EffectChain::record(QRhiCommandBuffer *cb) {
    for (const Pass &pass : m_passes) {
        if (pass.entry->compute) {
            const QRhiCommandBuffer::DynamicOffset offset{kComputeParamsBinding, pass.dynamicOffset};
            cb->beginComputePass();
            cb->setComputePipeline(pass.entry->computePipeline.get());
            cb->setShaderResources(pass.bindings, 1, &offset);
            cb->dispatch(groupCount(pass.size.width()), groupCount(pass.size.height()), 1);
            cb->endComputePass();
            continue;
        }
        const QRhiCommandBuffer::DynamicOffset offset{kGraphicsParamsBinding, pass.dynamicOffset};
        cb->beginPass(pass.target, kTransparent, QRhiDepthStencilClearValue());
        cb->setGraphicsPipeline(pass.entry->graphics.get());
        cb->setViewport(QRhiViewport(0, 0, static_cast<float>(pass.size.width()), static_cast<float>(pass.size.height())));
        cb->setShaderResources(pass.bindings, 1, &offset);
        const QRhiCommandBuffer::VertexInput input{m_fullscreen.vertices, 0};
        cb->setVertexInput(0, 1, &input);
        cb->draw(kFullscreenVertexCount);
        cb->endPass();
    }
}

} // namespace zexium::UI
