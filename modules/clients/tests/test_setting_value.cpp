#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <cstdint>
#include <doctest/doctest.h>
#include <string>
#include <zexium/clients/setting_value.hpp>

using namespace zexium::Clients;

TEST_CASE("alternatives are selected by the stored type") {
    CHECK(SettingValue{}.get<std::monostate>() != nullptr);
    CHECK(*SettingValue{true}.get<bool>());
    CHECK(*SettingValue{std::int64_t{1920}}.get<std::int64_t>() == 1920);
    CHECK(*SettingValue{0.5}.get<double>() == 0.5);
    CHECK(*SettingValue{"Dark"}.get<std::string>() == "Dark");
    CHECK(SettingValue{"Dark"}.get<bool>() == nullptr);
}

TEST_CASE("equality compares type and nested content") {
    const SettingValue nested{SettingObject{{"a", SettingValue{SettingArray{SettingValue{1}, SettingValue{"x"}}}}}};
    CHECK(nested == SettingValue{SettingObject{{"a", SettingValue{SettingArray{SettingValue{1}, SettingValue{"x"}}}}}});
    CHECK(nested != SettingValue{SettingObject{{"a", SettingValue{SettingArray{SettingValue{1}}}}}});
    CHECK(SettingValue{std::int64_t{1}} != SettingValue{1.0});
}

TEST_CASE("find returns the entry or nullptr") {
    const SettingObject object{{"theme", SettingValue{"Dark"}}};
    REQUIRE(find(object, "theme") != nullptr);
    CHECK(*find(object, "theme")->get<std::string>() == "Dark");
    CHECK(find(object, "missing") == nullptr);
}

TEST_CASE("set replaces an existing key and appends a new key") {
    SettingObject object;
    set(object, "theme", SettingValue{"Dark"});
    set(object, "theme", SettingValue{"Light"});
    set(object, "undoCount", SettingValue{32});
    REQUIRE(object.size() == 2);
    CHECK(*find(object, "theme")->get<std::string>() == "Light");
    CHECK(object.back().first == "undoCount");
}
