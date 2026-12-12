#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <cstdint>
#include <doctest/doctest.h>
#include <optional>
#include <string>
#include <string_view>
#include <vector>
#include <zexium/features/settings/defaults.hpp>
#include <zexium/features/settings/theme.hpp>
#include <zexium/features/settings/window_geometry.hpp>

using namespace zexium;
using namespace zexium::Features::Settings;
using Clients::SettingArray;
using Clients::SettingObject;
using Clients::SettingValue;

namespace {

[[nodiscard]] auto environment() -> Clients::EnvironmentClient {
    return Clients::EnvironmentClient{
        .variable = [](std::string_view name) -> std::optional<std::string> { return name == "LV2_PATH" ? std::optional<std::string>{"/opt/lv2::/usr/lib/lv2"} : std::nullopt; },
        .homeDirectory = [] { return std::string{"/home/user"}; },
        .listSeparator = ':',
    };
}

[[nodiscard]] auto textsOf(const SettingValue *value) -> std::vector<std::string> {
    std::vector<std::string> texts;
    REQUIRE(value != nullptr);
    REQUIRE(value->get<SettingArray>() != nullptr);
    for (const SettingValue &element : *value->get<SettingArray>())
        texts.push_back(*element.get<std::string>());
    return texts;
}

} // namespace

TEST_CASE("defaults carry the legacy scalar values with their types") {
    const SettingObject defaults = defaultSettings(environment());
    CHECK(*Clients::find(defaults, "theme") == SettingValue{std::string{"Dark"}});
    CHECK(*Clients::find(defaults, "maxImageSize") == SettingValue{std::int64_t{8192}});
    CHECK(*Clients::find(defaults, "defaultProjectFps") == SettingValue{60.0});
    CHECK(*Clients::find(defaults, "enableSnap") == SettingValue{true});
    CHECK(Clients::find(defaults, "packageRepositoryUrls") != nullptr);
}

TEST_CASE("plugin paths list environment, home, relative name and system directories without duplicates") {
    const SettingObject defaults = defaultSettings(environment());
    const std::vector<std::string> expected{"/opt/lv2", "/usr/lib/lv2", "/home/user/.lv2", "lv2", "/usr/local/lib/lv2"};
    CHECK(textsOf(Clients::find(defaults, "pluginPathsLV2")) == expected);
    const std::vector<std::string> jsfx{"/home/user/.jsfx", "jsfx"};
    CHECK(textsOf(Clients::find(defaults, "pluginPathsJSFX")) == jsfx);
    CHECK(*Clients::find(defaults, "pluginEnableVST3") == SettingValue{true});
}

TEST_CASE("initialState overlays saved values and merges shortcuts by key") {
    SettingObject savedShortcuts;
    Clients::set(savedShortcuts, "project.save", SettingValue{std::string{"Ctrl+Alt+S"}});
    SettingObject saved;
    Clients::set(saved, "undoCount", SettingValue{std::int64_t{8}});
    Clients::set(saved, "shortcuts", SettingValue{savedShortcuts});
    Clients::set(saved, "recentProjects", SettingValue{SettingArray{SettingValue{std::string{"a.zxm"}}}});

    const State state = initialState(environment(), saved);
    CHECK_FALSE(state.failure.has_value());
    CHECK(*Clients::find(state.values, "undoCount") == SettingValue{std::int64_t{8}});
    CHECK(Clients::find(state.values, "recentProjects") != nullptr);
    const auto *shortcuts = Clients::find(state.values, "shortcuts")->get<SettingObject>();
    REQUIRE(shortcuts != nullptr);
    CHECK(*Clients::find(*shortcuts, "project.save") == SettingValue{std::string{"Ctrl+Alt+S"}});
    CHECK(*Clients::find(*shortcuts, "project.new") == SettingValue{std::string{"Ctrl+N"}});
}

TEST_CASE("initialState keeps the defaults and records the failure when loading fails") {
    const Clients::SettingsStorageError malformed{.kind = Clients::SettingsStorageError::Kind::malformed, .detail = "bad json"};
    const State state = initialState(environment(), std::unexpected{malformed});
    CHECK(state.failure == malformed);
    CHECK(*Clients::find(state.values, "theme") == SettingValue{std::string{"Dark"}});
}

TEST_CASE("theme is derived from the theme setting") {
    State state;
    CHECK(theme(state) == Theme::system);
    Clients::set(state.values, "theme", SettingValue{std::string{"Dark"}});
    CHECK(theme(state) == Theme::dark);
    Clients::set(state.values, "theme", SettingValue{std::string{"Light"}});
    CHECK(theme(state) == Theme::light);
    Clients::set(state.values, "theme", SettingValue{std::string{"System"}});
    CHECK(theme(state) == Theme::system);
}

TEST_CASE("window geometry decodes integers and integral reals, and rejects incomplete objects") {
    SettingObject object;
    Clients::set(object, "x", SettingValue{std::int64_t{5}});
    Clients::set(object, "y", SettingValue{6.0});
    Clients::set(object, "width", SettingValue{std::int64_t{700}});
    Clients::set(object, "height", SettingValue{std::int64_t{400}});
    CHECK(decodeWindowGeometry(SettingValue{object}) == WindowGeometry{.x = 5, .y = 6, .width = 700, .height = 400, .maximized = false});

    Clients::set(object, "y", SettingValue{6.5});
    CHECK_FALSE(decodeWindowGeometry(SettingValue{object}).has_value());
    CHECK_FALSE(decodeWindowGeometry(SettingValue{std::string{"x"}}).has_value());
}
