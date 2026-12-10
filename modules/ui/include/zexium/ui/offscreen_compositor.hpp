#pragma once
#include <QImage>
#include <QSize>
#include <memory>
#include <optional>
#include <rhi/qrhi.h>
#include <zexium/ui/composite_snapshot.hpp>

class QVulkanInstance;

namespace zexium::Core {
class VideoFrameStore;
}

namespace zexium::UI {

class InputTextureCache;
class CompositePipeline;

/// ヘッドレス QRhi でプレビューと同一の入力正規化・合成パイプラインを駆動し、sRGB RGBA8 の QImage を返す。
/// 生成したスレッドでのみ使用する（QRhi はスレッドアフィニティを持つ）。
class OffscreenCompositor {
  public:
    /// QRhi またはパイプラインを初期化できない場合は nullptr。
    [[nodiscard]] static auto create() -> std::unique_ptr<OffscreenCompositor>;

    ~OffscreenCompositor();

    OffscreenCompositor(const OffscreenCompositor &) = delete;
    auto operator=(const OffscreenCompositor &) -> OffscreenCompositor & = delete;
    OffscreenCompositor(OffscreenCompositor &&) = delete;
    auto operator=(OffscreenCompositor &&) -> OffscreenCompositor & = delete;

    /// snapshot を output サイズで描画する。snapshot.clips（エフェクト列を含む）は呼び出し中生存させる。
    [[nodiscard]] auto render(const CompositeSnapshot &snapshot, const Core::VideoFrameStore *store, QSize output) -> std::optional<QImage>;

  private:
    OffscreenCompositor();

    [[nodiscard]] auto initialize() -> bool;
    [[nodiscard]] auto ensureOutput(QSize size) -> bool;

    std::unique_ptr<QVulkanInstance> m_instance;
    std::unique_ptr<QRhi> m_rhi;
    std::unique_ptr<InputTextureCache> m_inputs;
    std::unique_ptr<CompositePipeline> m_pipeline;
    std::unique_ptr<QRhiTexture> m_outputTexture;
    std::unique_ptr<QRhiTextureRenderTarget> m_outputTarget;
    std::unique_ptr<QRhiRenderPassDescriptor> m_outputPass;
};

} // namespace zexium::UI
