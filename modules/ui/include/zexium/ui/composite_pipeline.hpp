#pragma once
#include <QColor>
#include <array>
#include <map>
#include <memory>
#include <rhi/qrhi.h>
#include <span>
#include <zexium/ui/composite_plan.hpp>
#include <zexium/ui/render_effect.hpp>

namespace zexium::UI {

class InputTextureCache;

/// レンダースレッド専用。リニア RGBA16F のピンポン 2 枚 + クリッピング用マスク 1 枚で DrawItem 列を単一パイプラインで合成する。
/// 各レイヤーは全画面三角形 1 枚で描画し、フラグメントシェーダが逆ホモグラフィで入力テクスチャを引く（3D 変換・ブレンド・マスクを 1 パスで処理）。
/// レイヤーごとの入力は、描画前に EffectChain のフィルターパス列を通す。
class CompositePipeline {
  public:
    explicit CompositePipeline(QRhi *rhi);
    ~CompositePipeline();

    CompositePipeline(const CompositePipeline &) = delete;
    auto operator=(const CompositePipeline &) -> CompositePipeline & = delete;
    CompositePipeline(CompositePipeline &&) = delete;
    auto operator=(CompositePipeline &&) -> CompositePipeline & = delete;

    [[nodiscard]] auto isAvailable() const -> bool { return m_shadersReady; }

    /// 描画パスの外側で呼ぶ。合成結果を内部テクスチャへ蓄積する。
    void composite(QRhiCommandBuffer *cb, QSize size, std::span<const DrawItem> items, const InputTextureCache &inputs);

    /// 合成結果を sRGB へ変換して target へ出力する。合成結果がない場合は background で塗りつぶす。
    void present(QRhiCommandBuffer *cb, QRhiRenderTarget *target, const QColor &background, const QRhiDepthStencilClearValue &depthStencilClear);

    /// 出力先 RenderPassDescriptor の再作成時に呼ぶ。
    void releaseOutput();

  private:
    using BindingsKey = std::array<const QRhiTexture *, 3>;

    [[nodiscard]] auto ensureTargets(QSize size) -> bool;
    [[nodiscard]] auto ensureLayerSlots(int slotCount) -> bool;
    [[nodiscard]] auto ensureLayerPipeline() -> bool;
    [[nodiscard]] auto ensureOutputPipeline(QRhiRenderTarget *target) -> bool;
    [[nodiscard]] auto layerBindings(QRhiTexture *background, QRhiTexture *layer, QRhiTexture *mask) -> QRhiShaderResourceBindings *;
    [[nodiscard]] auto slotOffset(int slot) const -> quint32;
    void releaseTargets();
    void drawLayer(QRhiCommandBuffer *cb, QRhiTextureRenderTarget *target, QRhiShaderResourceBindings *bindings, int slot);

    QRhi *m_rhi;
    QShader m_vertexShader;
    QShader m_layerShader;
    QShader m_outputShader;
    bool m_shadersReady = false;

    std::unique_ptr<QRhiSampler> m_sampler;
    std::unique_ptr<QRhiBuffer> m_vertices;
    std::unique_ptr<QRhiBuffer> m_layerParams;
    std::unique_ptr<QRhiBuffer> m_outputParams;
    std::unique_ptr<EffectChain> m_effects;
    int m_layerSlots = 0;
    int m_slotStride = 0;
    bool m_verticesUploaded = false;

    QSize m_size;
    std::array<std::unique_ptr<QRhiTexture>, 3> m_textures;
    std::array<std::unique_ptr<QRhiTextureRenderTarget>, 3> m_targets;
    std::unique_ptr<QRhiRenderPassDescriptor> m_targetPass;
    std::unique_ptr<QRhiGraphicsPipeline> m_layerPipeline;
    std::map<BindingsKey, std::unique_ptr<QRhiShaderResourceBindings>> m_layerBindings;
    std::array<std::unique_ptr<QRhiShaderResourceBindings>, 2> m_outputBindings;
    std::unique_ptr<QRhiGraphicsPipeline> m_outputPipeline;
    quint64 m_inputEpoch = 0;
    int m_current = 0;
    bool m_ready = false;
};

} // namespace zexium::UI
