#pragma once
#include <string>
#include <zexium/clients/setting_value.hpp>
#include <zexium/features/settings/state.hpp>

namespace zexium::Features::Settings {

enum class Theme { system, light, dark };

/// 設定値 "theme"（"Dark"、"Light"、それ以外は "System" 扱い）から導出するテーマ。旧 ThemeController の状態に相当する。
[[nodiscard]] inline auto theme(const State &state) -> Theme {
    const Clients::SettingValue *value = Clients::find(state.values, "theme");
    const std::string *name = value == nullptr ? nullptr : value->get<std::string>();
    if (name == nullptr)
        return Theme::system;
    if (*name == "Dark")
        return Theme::dark;
    if (*name == "Light")
        return Theme::light;
    return Theme::system;
}

} // namespace zexium::Features::Settings
