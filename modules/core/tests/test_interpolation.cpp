#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <array>
#include <cmath>
#include <doctest/doctest.h>
#include <numbers>
#include <zexium/core/interpolation.hpp>

using namespace zexium::Core;

namespace {
constexpr double kTolerance = 1e-9;
auto near(double actual, double expected, double tolerance = kTolerance) -> bool { return std::abs(actual - expected) <= tolerance; }
} // namespace

TEST_CASE("names round-trip for every interpolation") {
    for (const Interpolation kind : allInterpolations()) {
        const auto parsed = parseInterpolation(interpolationName(kind));
        REQUIRE(parsed.has_value());
        CHECK(*parsed == kind);
    }
    CHECK(allInterpolations().size() == static_cast<std::size_t>(Interpolation::alternate) + 1);
}

TEST_CASE("persisted names are stable") {
    CHECK(parseInterpolation("none") == Interpolation::none);
    CHECK(parseInterpolation("linear") == Interpolation::linear);
    CHECK(parseInterpolation("ease_in_out_sine") == Interpolation::easeInOutSine);
    CHECK(parseInterpolation("ease_out_in_elastic") == Interpolation::easeOutInElastic);
    CHECK(parseInterpolation("ease_out_bounce") == Interpolation::easeOutBounce);
    CHECK(parseInterpolation("custom") == Interpolation::custom);
    CHECK(parseInterpolation("random") == Interpolation::random);
    CHECK(parseInterpolation("alternate") == Interpolation::alternate);
    CHECK_FALSE(parseInterpolation("ease_in_unknown").has_value());
    CHECK_FALSE(parseInterpolation("").has_value());
}

TEST_CASE("list order starts with none and ends with the step modes") {
    const auto all = allInterpolations();
    CHECK(all.front() == Interpolation::none);
    CHECK(all[all.size() - 3] == Interpolation::custom);
    CHECK(all.back() == Interpolation::alternate);
}

TEST_CASE("hasEasing is false for step modes only") {
    CHECK_FALSE(hasEasing(Interpolation::none));
    CHECK_FALSE(hasEasing(Interpolation::random));
    CHECK_FALSE(hasEasing(Interpolation::alternate));
    CHECK(hasEasing(Interpolation::linear));
    CHECK(hasEasing(Interpolation::easeOutBounce));
    CHECK(hasEasing(Interpolation::custom));
}

TEST_CASE("every built-in easing maps 0 to 0 and 1 to 1") {
    for (const Interpolation kind : allInterpolations()) {
        if (!hasEasing(kind) || kind == Interpolation::custom)
            continue;
        CAPTURE(interpolationName(kind));
        CHECK(near(evaluateEasing(kind, 0.0), 0.0));
        CHECK(near(evaluateEasing(kind, 1.0), 1.0));
    }
}

TEST_CASE("reference values") {
    CHECK(near(evaluateEasing(Interpolation::linear, 0.3), 0.3));
    CHECK(near(evaluateEasing(Interpolation::easeInQuad, 0.5), 0.25));
    CHECK(near(evaluateEasing(Interpolation::easeOutQuad, 0.5), 0.75));
    CHECK(near(evaluateEasing(Interpolation::easeInOutQuad, 0.25), 0.125));
    CHECK(near(evaluateEasing(Interpolation::easeInOutCubic, 0.25), 0.0625));
    CHECK(near(evaluateEasing(Interpolation::easeOutInCubic, 0.25), 0.4375));
    CHECK(near(evaluateEasing(Interpolation::easeInQuint, 0.5), 0.03125));
    CHECK(near(evaluateEasing(Interpolation::easeInSine, 0.5), 1.0 - std::cos(std::numbers::pi / 4.0)));
    CHECK(near(evaluateEasing(Interpolation::easeInOutSine, 0.5), 0.5));
    CHECK(near(evaluateEasing(Interpolation::easeInExpo, 0.5), std::pow(2.0, -5.0)));
    CHECK(near(evaluateEasing(Interpolation::easeInOutExpo, 0.5), 0.5));
    CHECK(near(evaluateEasing(Interpolation::easeInCirc, 0.6), 1.0 - 0.8));
    CHECK(near(evaluateEasing(Interpolation::easeOutBounce, 0.5), 7.5625 * (0.5 - 1.5 / 2.75) * (0.5 - 1.5 / 2.75) + 0.75));
    CHECK(near(evaluateEasing(Interpolation::easeInBack, 0.5), 2.70158 * 0.125 - 1.70158 * 0.25));
}

TEST_CASE("elastic easing depends on the shape") {
    const double base = evaluateEasing(Interpolation::easeOutElastic, 0.4);
    const double wide = evaluateEasing(Interpolation::easeOutElastic, 0.4, EasingShape{.amplitude = 2.0, .period = 0.6});
    CHECK_FALSE(near(base, wide));
}

TEST_CASE("step modes are evaluated as linear progress") {
    CHECK(near(evaluateEasing(Interpolation::none, 0.3), 0.3));
    CHECK(near(evaluateEasing(Interpolation::random, 0.3), 0.3));
    CHECK(near(evaluateEasing(Interpolation::alternate, 0.3), 0.3));
}

TEST_CASE("custom bezier") {
    constexpr std::array<double, 6> diagonal{0.25, 0.25, 0.75, 0.75, 1.0, 1.0};
    CHECK(near(evaluateEasing(Interpolation::custom, 0.5, {}, diagonal), 0.5, 1e-4));
    CHECK(near(evaluateEasing(Interpolation::custom, 0.5), 0.5));
    constexpr std::array<double, 5> incomplete{0.25, 0.25, 0.75, 0.75, 1.0};
    CHECK(near(evaluateEasing(Interpolation::custom, 0.3, {}, incomplete), 0.3));
}

TEST_CASE("custom bezier with two segments passes through the joint") {
    constexpr std::array<double, 12> twoSegments{0.1, 0.0, 0.4, 0.5, 0.5, 0.5, 0.6, 0.5, 0.9, 1.0, 1.0, 1.0};
    CHECK(near(evaluateEasing(Interpolation::custom, 0.5, {}, twoSegments), 0.5, 1e-4));
    CHECK(near(evaluateEasing(Interpolation::custom, 1.0, {}, twoSegments), 1.0, 1e-4));
}
