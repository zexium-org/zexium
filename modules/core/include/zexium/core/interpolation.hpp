#pragma once
#include <optional>
#include <span>
#include <string_view>

namespace zexium::Core {

/// キーフレーム間の補間方式。none / random / alternate はステップ方式で、イージング関数を持たない。
/// 列挙順は interpolationName() と allInterpolations() の順序と一致する。
enum class Interpolation : unsigned char {
    none,
    linear,
    easeInSine,
    easeOutSine,
    easeInOutSine,
    easeOutInSine,
    easeInQuad,
    easeOutQuad,
    easeInOutQuad,
    easeOutInQuad,
    easeInCubic,
    easeOutCubic,
    easeInOutCubic,
    easeOutInCubic,
    easeInQuart,
    easeOutQuart,
    easeInOutQuart,
    easeOutInQuart,
    easeInQuint,
    easeOutQuint,
    easeInOutQuint,
    easeOutInQuint,
    easeInExpo,
    easeOutExpo,
    easeInOutExpo,
    easeOutInExpo,
    easeInCirc,
    easeOutCirc,
    easeInOutCirc,
    easeOutInCirc,
    easeInBack,
    easeOutBack,
    easeInOutBack,
    easeOutInBack,
    easeInElastic,
    easeOutElastic,
    easeInOutElastic,
    easeOutInElastic,
    easeInBounce,
    easeOutBounce,
    easeInOutBounce,
    easeOutInBounce,
    custom,
    random,
    alternate,
};

/// 弾性イージングの形状。
struct EasingShape {
    double amplitude = 1.0;
    double period = 0.3;
    friend auto operator==(const EasingShape &, const EasingShape &) -> bool = default;
};

/// 永続化名（例: "ease_in_out_sine"）。
[[nodiscard]] auto interpolationName(Interpolation kind) noexcept -> std::string_view;
/// 永続化名から補間方式を引く。未知の名前は nullopt。
[[nodiscard]] auto parseInterpolation(std::string_view name) -> std::optional<Interpolation>;
/// 列挙順の全方式。
[[nodiscard]] auto allInterpolations() noexcept -> std::span<const Interpolation>;
/// イージング関数を持つ方式（linear から custom まで）か。
[[nodiscard]] constexpr auto hasEasing(Interpolation kind) noexcept -> bool { return kind >= Interpolation::linear && kind <= Interpolation::custom; }

/// 正規化時間 t（0〜1）をイージング後の進行度へ写像する。
/// custom は bezier を 6 要素ずつの区間（cp1x, cp1y, cp2x, cp2y, endX, endY）として解釈する。
/// hasEasing() が false の方式は線形（t）を返す。
[[nodiscard]] auto evaluateEasing(Interpolation kind, double t, const EasingShape &shape = {}, std::span<const double> bezier = {}) noexcept -> double;

} // namespace zexium::Core
