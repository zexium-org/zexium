#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <doctest/doctest.h>
#include <type_traits>
#include <unordered_set>
#include <zexium/core/ids.hpp>
#include <zexium/core/param_value.hpp>

using namespace zexium::Core;

static_assert(!std::is_convertible_v<int, ClipId>);
static_assert(!std::is_convertible_v<ClipId, int>);
static_assert(!std::is_convertible_v<ClipId, SceneId>);
static_assert(!std::is_same_v<FrameIndex, FrameCount>);
static_assert(std::is_trivially_copyable_v<ClipId>);

TEST_CASE("StrongInt: default is zero, value round-trips") {
    CHECK(ClipId{}.value() == 0);
    CHECK(ClipId{42}.value() == 42);
}

TEST_CASE("StrongInt: comparison and hashing") {
    CHECK(ClipId{1} == ClipId{1});
    CHECK(ClipId{1} < ClipId{2});
    std::unordered_set<ClipId> set{ClipId{1}, ClipId{2}, ClipId{1}};
    CHECK(set.size() == 2);
}

TEST_CASE("FrameIndex and FrameCount arithmetic") {
    constexpr FrameIndex start{10};
    constexpr FrameCount length{5};
    static_assert(start + length == FrameIndex{15});
    static_assert(FrameIndex{15} - start == length);
    static_assert(FrameIndex{15} - length == start);
    static_assert(length + length == FrameCount{10});
    static_assert(length - FrameCount{2} == FrameCount{3});
}

TEST_CASE("toDouble converts numeric values only") {
    CHECK(toDouble(ParamValue{2.5}) == 2.5);
    CHECK(toDouble(ParamValue{std::int64_t{7}}) == 7.0);
    CHECK(toDouble(ParamValue{true}) == 1.0);
    CHECK(!toDouble(ParamValue{std::string{"12"}}).has_value());
    CHECK(!toDouble(ParamValue{}).has_value());
}

TEST_CASE("ParamValue: string literal selects std::string") {
    const ParamValue value{"abc"};
    CHECK(std::holds_alternative<std::string>(value));
}
