#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <numbers>
#include <unordered_map>
#include <zexium/core/interpolation.hpp>

namespace zexium::Core {

namespace {

constexpr std::size_t kInterpolationCount = static_cast<std::size_t>(Interpolation::alternate) + 1;

constexpr std::array<std::string_view, kInterpolationCount> kNames = {
    "none",
    "linear",
    "ease_in_sine",
    "ease_out_sine",
    "ease_in_out_sine",
    "ease_out_in_sine",
    "ease_in_quad",
    "ease_out_quad",
    "ease_in_out_quad",
    "ease_out_in_quad",
    "ease_in_cubic",
    "ease_out_cubic",
    "ease_in_out_cubic",
    "ease_out_in_cubic",
    "ease_in_quart",
    "ease_out_quart",
    "ease_in_out_quart",
    "ease_out_in_quart",
    "ease_in_quint",
    "ease_out_quint",
    "ease_in_out_quint",
    "ease_out_in_quint",
    "ease_in_expo",
    "ease_out_expo",
    "ease_in_out_expo",
    "ease_out_in_expo",
    "ease_in_circ",
    "ease_out_circ",
    "ease_in_out_circ",
    "ease_out_in_circ",
    "ease_in_back",
    "ease_out_back",
    "ease_in_out_back",
    "ease_out_in_back",
    "ease_in_elastic",
    "ease_out_elastic",
    "ease_in_out_elastic",
    "ease_out_in_elastic",
    "ease_in_bounce",
    "ease_out_bounce",
    "ease_in_out_bounce",
    "ease_out_in_bounce",
    "custom",
    "random",
    "alternate",
};

constexpr auto makeAll() -> std::array<Interpolation, kInterpolationCount> {
    std::array<Interpolation, kInterpolationCount> all{};
    for (std::size_t i = 0; i < all.size(); ++i)
        all[i] = static_cast<Interpolation>(i);
    return all;
}
constexpr auto kAll = makeAll();

constexpr int kFirstFamilyIndex = static_cast<int>(Interpolation::easeInSine);
constexpr int kFormsPerFamily = 4;
static_assert(static_cast<int>(Interpolation::easeInQuad) - kFirstFamilyIndex == 1 * kFormsPerFamily);
static_assert(static_cast<int>(Interpolation::easeInExpo) - kFirstFamilyIndex == 5 * kFormsPerFamily);
static_assert(static_cast<int>(Interpolation::easeInBack) - kFirstFamilyIndex == 7 * kFormsPerFamily);
static_assert(static_cast<int>(Interpolation::easeInBounce) - kFirstFamilyIndex == 9 * kFormsPerFamily);
static_assert(static_cast<int>(Interpolation::custom) - kFirstFamilyIndex == 10 * kFormsPerFamily);

enum class Form { in, out, inOut, outIn };

constexpr double kPi = std::numbers::pi;
constexpr double kBackOvershoot = 1.70158;

auto easeSine(Form form, double t) -> double {
    switch (form) {
    case Form::in:
        return 1.0 - std::cos(t * kPi / 2.0);
    case Form::out:
        return std::sin(t * kPi / 2.0);
    case Form::inOut:
        return -(std::cos(kPi * t) - 1.0) / 2.0;
    case Form::outIn:
        return t < 0.5 ? std::sin(t * kPi) / 2.0 : (1.0 - std::cos((t * 2.0 - 1.0) * kPi / 2.0)) / 2.0 + 0.5;
    }
    return t;
}

auto easePower(Form form, double t, double degree) -> double {
    switch (form) {
    case Form::in:
        return std::pow(t, degree);
    case Form::out:
        return 1.0 - std::pow(1.0 - t, degree);
    case Form::inOut:
        return t < 0.5 ? std::pow(2.0, degree - 1.0) * std::pow(t, degree) : 1.0 - std::pow(-2.0 * t + 2.0, degree) / 2.0;
    case Form::outIn:
        return t < 0.5 ? (1.0 - std::pow(1.0 - 2.0 * t, degree)) / 2.0 : std::pow(2.0 * t - 1.0, degree) / 2.0 + 0.5;
    }
    return t;
}

auto easeExpo(Form form, double t) -> double {
    switch (form) {
    case Form::in:
        return t == 0.0 ? 0.0 : std::pow(2.0, 10.0 * t - 10.0);
    case Form::out:
        return t == 1.0 ? 1.0 : 1.0 - std::pow(2.0, -10.0 * t);
    case Form::inOut:
        if (t == 0.0 || t == 1.0)
            return t;
        return t < 0.5 ? std::pow(2.0, 20.0 * t - 10.0) / 2.0 : (2.0 - std::pow(2.0, -20.0 * t + 10.0)) / 2.0;
    case Form::outIn:
        if (t == 0.0 || t == 1.0)
            return t;
        return t < 0.5 ? (1.0 - std::pow(2.0, -20.0 * t)) / 2.0 : std::pow(2.0, 20.0 * t - 20.0) / 2.0 + 0.5;
    }
    return t;
}

auto easeCirc(Form form, double t) -> double {
    switch (form) {
    case Form::in:
        return 1.0 - std::sqrt(1.0 - t * t);
    case Form::out:
        return std::sqrt(1.0 - (t - 1.0) * (t - 1.0));
    case Form::inOut:
        return t < 0.5 ? (1.0 - std::sqrt(1.0 - 4.0 * t * t)) / 2.0 : (std::sqrt(1.0 - (-2.0 * t + 2.0) * (-2.0 * t + 2.0)) + 1.0) / 2.0;
    case Form::outIn:
        return t < 0.5 ? std::sqrt(1.0 - (2.0 * t - 1.0) * (2.0 * t - 1.0)) / 2.0 : (1.0 - std::sqrt(1.0 - (2.0 * t - 1.0) * (2.0 * t - 1.0))) / 2.0 + 0.5;
    }
    return t;
}

auto easeBack(Form form, double t) -> double {
    constexpr double c1 = kBackOvershoot;
    constexpr double c2 = kBackOvershoot * 1.525;
    constexpr double c3 = kBackOvershoot + 1.0;
    const auto in = [](double u) { return c3 * u * u * u - c1 * u * u; };
    const auto out = [](double u) { return 1.0 + c3 * (u - 1.0) * (u - 1.0) * (u - 1.0) + c1 * (u - 1.0) * (u - 1.0); };
    switch (form) {
    case Form::in:
        return in(t);
    case Form::out:
        return out(t);
    case Form::inOut:
        return t < 0.5 ? ((2.0 * t) * (2.0 * t) * ((c2 + 1.0) * 2.0 * t - c2)) / 2.0 : ((2.0 * t - 2.0) * (2.0 * t - 2.0) * ((c2 + 1.0) * (2.0 * t - 2.0) + c2) + 2.0) / 2.0;
    case Form::outIn:
        return t < 0.5 ? out(2.0 * t) / 2.0 : in(2.0 * t - 1.0) / 2.0 + 0.5;
    }
    return t;
}

auto easeElastic(Form form, double t, const EasingShape &shape) -> double {
    const double a = shape.amplitude;
    const double period = shape.period;
    const double c4 = (2.0 * kPi) / period;
    const auto in = [&](double u) { return -a * std::pow(2.0, 10.0 * u - 10.0) * std::sin((u - 1.0 - period / 4.0) * c4); };
    const auto out = [&](double u) { return a * std::pow(2.0, -10.0 * u) * std::sin((u - period / 4.0) * c4) + 1.0; };
    if (t == 0.0 || t == 1.0)
        return t;
    switch (form) {
    case Form::in:
        return in(t);
    case Form::out:
        return out(t);
    case Form::inOut: {
        const double c5 = (2.0 * kPi) / (period * 1.5);
        return t < 0.5 ? -(a * std::pow(2.0, 20.0 * t - 10.0) * std::sin((20.0 * t - 11.125) * c5)) / 2.0 : (a * std::pow(2.0, -20.0 * t + 10.0) * std::sin((20.0 * t - 11.125) * c5)) / 2.0 + 1.0;
    }
    case Form::outIn:
        return t < 0.5 ? out(2.0 * t) / 2.0 : in(2.0 * t - 1.0) / 2.0 + 0.5;
    }
    return t;
}

auto outBounce(double x) -> double {
    constexpr double n1 = 7.5625;
    constexpr double d1 = 2.75;
    if (x < 1.0 / d1)
        return n1 * x * x;
    if (x < 2.0 / d1) {
        x -= 1.5 / d1;
        return n1 * x * x + 0.75;
    }
    if (x < 2.5 / d1) {
        x -= 2.25 / d1;
        return n1 * x * x + 0.9375;
    }
    x -= 2.625 / d1;
    return n1 * x * x + 0.984375;
}

auto easeBounce(Form form, double t) -> double {
    switch (form) {
    case Form::in:
        return 1.0 - outBounce(1.0 - t);
    case Form::out:
        return outBounce(t);
    case Form::inOut:
        return t < 0.5 ? (1.0 - outBounce(1.0 - 2.0 * t)) / 2.0 : (1.0 + outBounce(2.0 * t - 1.0)) / 2.0;
    case Form::outIn:
        return t < 0.5 ? outBounce(2.0 * t) / 2.0 : (1.0 - outBounce(1.0 - 2.0 * (t - 0.5))) / 2.0 + 0.5;
    }
    return t;
}

/// x に対する 3 次ベジェの媒介変数 t をニュートン法で求める。
auto solveBezierT(double x, double x1, double x2) -> double {
    if (x1 == x2 && x1 == x)
        return x;
    double t = x;
    for (int i = 0; i < 8; ++i) {
        const double oneMinusT = 1.0 - t;
        const double currentX = 3 * oneMinusT * oneMinusT * t * x1 + 3 * oneMinusT * t * t * x2 + t * t * t;
        const double error = currentX - x;
        if (std::abs(error) < 1e-5)
            return t;
        const double slope = 3 * oneMinusT * oneMinusT * x1 + 6 * oneMinusT * t * (x2 - x1) + 3 * t * t * (1.0 - x2);
        if (std::abs(slope) < 1e-6)
            break;
        t -= error / slope;
    }
    return std::clamp(t, 0.0, 1.0);
}

constexpr std::size_t kBezierSegmentSize = 6;

/// bezier は (cp1x, cp1y, cp2x, cp2y, endX, endY) の区間列。端数の要素は無視する。
auto easeCustom(double x, std::span<const double> bezier) -> double {
    double prevX = 0.0;
    double prevY = 0.0;
    for (std::size_t i = 0; i + kBezierSegmentSize <= bezier.size(); i += kBezierSegmentSize) {
        const auto segment = bezier.subspan(i, kBezierSegmentSize);
        const double endX = segment[4];
        const double endY = segment[5];
        const bool isLast = i + kBezierSegmentSize * 2 > bezier.size();
        if (x <= endX || isLast) {
            const double range = endX - prevX;
            if (range < 1e-6)
                return endY;
            const double t = solveBezierT((x - prevX) / range, (segment[0] - prevX) / range, (segment[2] - prevX) / range);
            const double u = 1.0 - t;
            return u * u * u * prevY + 3 * u * u * t * segment[1] + 3 * u * t * t * segment[3] + t * t * t * endY;
        }
        prevX = endX;
        prevY = endY;
    }
    return x;
}

} // namespace

auto interpolationName(Interpolation kind) noexcept -> std::string_view { return kNames[static_cast<std::size_t>(kind)]; }

auto parseInterpolation(std::string_view name) -> std::optional<Interpolation> {
    static const std::unordered_map<std::string_view, Interpolation> byName = [] {
        std::unordered_map<std::string_view, Interpolation> map;
        for (const Interpolation kind : kAll)
            map.emplace(interpolationName(kind), kind);
        return map;
    }();
    const auto it = byName.find(name);
    return it == byName.end() ? std::nullopt : std::optional{it->second};
}

auto allInterpolations() noexcept -> std::span<const Interpolation> { return kAll; }

auto evaluateEasing(Interpolation kind, double t, const EasingShape &shape, std::span<const double> bezier) noexcept -> double {
    if (kind == Interpolation::custom)
        return easeCustom(t, bezier);
    if (!hasEasing(kind) || kind == Interpolation::linear)
        return t;
    const int index = static_cast<int>(kind) - kFirstFamilyIndex;
    const auto form = static_cast<Form>(index % kFormsPerFamily);
    switch (index / kFormsPerFamily) {
    case 0:
        return easeSine(form, t);
    case 1:
        return easePower(form, t, 2.0);
    case 2:
        return easePower(form, t, 3.0);
    case 3:
        return easePower(form, t, 4.0);
    case 4:
        return easePower(form, t, 5.0);
    case 5:
        return easeExpo(form, t);
    case 6:
        return easeCirc(form, t);
    case 7:
        return easeBack(form, t);
    case 8:
        return easeElastic(form, t, shape);
    case 9:
        return easeBounce(form, t);
    default:
        return t;
    }
}

} // namespace zexium::Core
