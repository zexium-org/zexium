#pragma once
#include <QSize>
#include <array>
#include <map>
#include <memory>
#include <optional>
#include <rhi/qrhi.h>
#include <rhi/qshader.h>
#include <span>
#include <tuple>
#include <unordered_map>
#include <vector>
#include <zexium/ui/effect_snapshot.hpp>

namespace zexium::UI {

/// レンダースレッド専用。クリップ単位の入力テクスチャへフィルターパス列（RenderEffect）を適用する。
/// 1 パス = 入力テクスチャ 1 枚 → 出力テクスチャ 1 枚。出力はクリップごとに 2 枚をピンポンで使い、フレーム内で保持する。
/// ユニフォームの配置は qsb のリフレクション（QShaderDescription）から取得し、EffectSnapshot のユニフォーム名で対応づける。
///
/// フレーム内の呼び出し順: beginFrame() → plan() ×N（リソース更新バッチへ書込）→ バッチを含むパスの実行 → record()。
class EffectChain {
  public:
    /// 全画面描画の共有リソース。所有しない。EffectChain より長く生存させること。
    struct Fullscreen {
        QShader vertexShader;
        QRhiBuffer *vertices = nullptr;
        QRhiSampler *sampler = nullptr;
    };

    EffectChain(QRhi *rhi, Fullscreen fullscreen);
    ~EffectChain();

    EffectChain(const EffectChain &) = delete;
    auto operator=(const EffectChain &) -> EffectChain & = delete;
    EffectChain(EffectChain &&) = delete;
    auto operator=(EffectChain &&) -> EffectChain & = delete;

    [[nodiscard]] auto isAvailable() const -> bool { return m_params != nullptr; }

    /// 前フレームで使われなかった出力を解放し、パス列を空にする。
    void beginFrame();

    /// 入力テクスチャを参照するバインディングを破棄する。入力テクスチャが再作成された場合に呼ぶ。beginFrame() の直前にのみ呼ぶこと。
    void invalidate();

    /// effects を input へ連鎖適用するパスを計画し、最終結果のテクスチャを返す。
    /// 適用できるパスが無い場合（空・未対応・資源不足）は input をそのまま返す。
    [[nodiscard]] auto plan(QRhiResourceUpdateBatch &batch, int clipId, QSize size, QRhiTexture *input, std::span<const EffectSnapshot> effects) -> QRhiTexture *;

    /// plan() で計画したパスを順に実行する。描画パスの外側で呼ぶ。
    void record(QRhiCommandBuffer *cb);

  private:
    struct UniformMember {
        QString name;
        int offset = 0;
        int size = 0;
        int components = 0;
        bool isInteger = false;
        bool isMatrix = false;
    };

    struct UniformLayout {
        int size = 0;
        std::vector<UniformMember> members{};
    };

    struct ShaderEntry {
        bool attempted = false;
        bool compute = false;
        QShader shader;
        UniformLayout layout;
        std::unique_ptr<QRhiGraphicsPipeline> graphics;
        std::unique_ptr<QRhiComputePipeline> computePipeline;
    };

    struct Targets {
        QSize size;
        bool used = false;
        std::array<std::unique_ptr<QRhiTexture>, 2> textures;
        std::array<std::unique_ptr<QRhiTextureRenderTarget>, 2> targets;
    };

    struct Pass {
        ShaderEntry *entry = nullptr;
        QRhiShaderResourceBindings *bindings = nullptr;
        QRhiTextureRenderTarget *target = nullptr;
        QSize size;
        quint32 dynamicOffset = 0;
    };

    using BindingsKey = std::tuple<int, const QRhiTexture *, const QRhiTexture *>;

    [[nodiscard]] auto shaderFor(EffectKind kind) -> ShaderEntry *;
    [[nodiscard]] auto ensureTargets(int clipId, QSize size) -> Targets *;
    [[nodiscard]] auto bindingsFor(EffectKind kind, const ShaderEntry &entry, QRhiTexture *input, QRhiTexture *output) -> QRhiShaderResourceBindings *;
    [[nodiscard]] auto ensurePipeline(ShaderEntry &entry, QRhiShaderResourceBindings *bindings) -> bool;
    [[nodiscard]] auto pack(const ShaderEntry &entry, const EffectSnapshot &effect, QSize size) const -> QByteArray;
    void releaseBindings();

    QRhi *m_rhi;
    Fullscreen m_fullscreen;
    bool m_computeSupported = false;
    int m_slotStride = 0;
    std::unique_ptr<QRhiBuffer> m_params;
    std::unique_ptr<QRhiRenderPassDescriptor> m_renderPass;
    std::array<ShaderEntry, kEffectKindCount> m_shaders;
    std::unordered_map<int, Targets> m_targets;
    /// 再作成で置き換えられた出力。束縛が破棄されるまで解放しない（アドレス再利用による取り違えを防ぐ）。
    std::vector<Targets> m_retired;
    std::map<BindingsKey, std::unique_ptr<QRhiShaderResourceBindings>> m_bindings;
    std::vector<Pass> m_passes;
};

} // namespace zexium::UI
