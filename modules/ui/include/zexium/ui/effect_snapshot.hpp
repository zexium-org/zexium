#pragma once
#include <QString>
#include <array>
#include <cstddef>
#include <optional>
#include <vector>

namespace zexium::UI {

class EffectModel;

/// フィルターパスとして GPU で実行するエフェクト。標準描画（transform）・テキスト・グループ制御は含まない。
enum class EffectKind : int {
    BorderBlur,
    ChromaticAberration,
    Clipping,
    ColorCorrection,
    DiagonalClipping,
    DiffuseLight,
    DirectionalBlur,
    DropShadow,
    ImageLoop,
    LensBlur,
    Mosaic,
    MotionBlur,
    PixelSorter,
    RadialBlur,
    Vibration,
};
inline constexpr std::size_t kEffectKindCount = static_cast<std::size_t>(EffectKind::Vibration) + 1;

/// シェーダーのユニフォームブロック内メンバーへ名前で対応づける値。最大 4 成分、未使用成分は 0。
struct UniformValue {
    QString name;
    std::array<float, 4> value{};

    auto operator==(const UniformValue &) const -> bool = default;
};

struct EffectSnapshot {
    EffectKind kind = EffectKind::Mosaic;
    std::vector<UniformValue> uniforms;
    /// クリップ内容の平行移動量（テクスチャ px、画面座標の向き＝右・下が正）。
    float offsetX = 0.0F;
    float offsetY = 0.0F;

    auto operator==(const EffectSnapshot &) const -> bool = default;
};

/// モデルがフィルターエフェクトであれば、relFrame 時点のパラメータをユニフォームへ解決する。それ以外は std::nullopt。
[[nodiscard]] auto resolveEffect(const EffectModel &model, int relFrame, double fps) -> std::optional<EffectSnapshot>;

} // namespace zexium::UI
