#include <cmath>
#include <cstdint>
#include <limits>
#include <utility>
#include <zexium/features/settings/window_geometry.hpp>

namespace zexium::Features::Settings {

namespace {

using Clients::SettingObject;
using Clients::SettingValue;

/// JSON は整数と実数を区別しないため、int の範囲に収まる整数値の実数も受け付ける。
[[nodiscard]] auto asInt(const SettingValue *value) -> std::optional<int> {
    if (value == nullptr)
        return std::nullopt;
    if (const auto *integer = value->get<std::int64_t>())
        return std::in_range<int>(*integer) ? std::optional<int>{static_cast<int>(*integer)} : std::nullopt;
    if (const auto *real = value->get<double>()) {
        constexpr double limit = std::numeric_limits<int>::max();
        return std::trunc(*real) == *real && std::abs(*real) <= limit ? std::optional<int>{static_cast<int>(*real)} : std::nullopt;
    }
    return std::nullopt;
}

} // namespace

auto windowGeometryKey(std::string_view windowId) -> std::string { return "windowGeometry_" + std::string{windowId}; }

auto encodeWindowGeometry(const WindowGeometry &geometry) -> SettingObject {
    SettingObject object;
    Clients::set(object, "x", SettingValue{std::int64_t{geometry.x}});
    Clients::set(object, "y", SettingValue{std::int64_t{geometry.y}});
    Clients::set(object, "width", SettingValue{std::int64_t{geometry.width}});
    Clients::set(object, "height", SettingValue{std::int64_t{geometry.height}});
    Clients::set(object, "maximized", SettingValue{geometry.maximized});
    return object;
}

auto decodeWindowGeometry(const SettingValue &value) -> std::optional<WindowGeometry> {
    const auto *object = value.get<SettingObject>();
    if (object == nullptr)
        return std::nullopt;
    const auto x = asInt(Clients::find(*object, "x"));
    const auto y = asInt(Clients::find(*object, "y"));
    const auto width = asInt(Clients::find(*object, "width"));
    const auto height = asInt(Clients::find(*object, "height"));
    if (!x || !y || !width || !height)
        return std::nullopt;
    const SettingValue *maximized = Clients::find(*object, "maximized");
    const bool *flag = maximized == nullptr ? nullptr : maximized->get<bool>();
    return WindowGeometry{.x = *x, .y = *y, .width = *width, .height = *height, .maximized = flag != nullptr && *flag};
}

auto windowGeometry(const State &state, std::string_view windowId) -> std::optional<WindowGeometry> {
    const SettingValue *value = Clients::find(state.values, windowGeometryKey(windowId));
    return value == nullptr ? std::nullopt : decodeWindowGeometry(*value);
}

} // namespace zexium::Features::Settings
