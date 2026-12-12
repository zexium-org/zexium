#pragma once
#include <optional>
#include <string>
#include <string_view>
#include <zexium/clients/setting_value.hpp>
#include <zexium/features/settings/state.hpp>

namespace zexium::Features::Settings {

/// ウィンドウの位置と大きさ。旧 WindowManager と同一の保存形式（キー windowGeometry_<id>、値 {x, y, width, height, maximized}）。
struct WindowGeometry {
    int x = 0;
    int y = 0;
    int width = 0;
    int height = 0;
    bool maximized = false;

    friend auto operator==(const WindowGeometry &, const WindowGeometry &) -> bool = default;
};

[[nodiscard]] auto windowGeometryKey(std::string_view windowId) -> std::string;
[[nodiscard]] auto encodeWindowGeometry(const WindowGeometry &geometry) -> Clients::SettingObject;
/// x、y、width、height が全て整数として読めるときだけ値を返す。maximized が無ければ false。
[[nodiscard]] auto decodeWindowGeometry(const Clients::SettingValue &value) -> std::optional<WindowGeometry>;
[[nodiscard]] auto windowGeometry(const State &state, std::string_view windowId) -> std::optional<WindowGeometry>;

} // namespace zexium::Features::Settings
