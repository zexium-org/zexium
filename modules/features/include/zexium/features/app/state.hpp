#pragma once
#include <optional>
#include <string>
#include <variant>
#include <zexium/features/about/state.hpp>
#include <zexium/features/app/destination.hpp>
#include <zexium/features/settings/state.hpp>
#include <zexium/features/system_settings/state.hpp>

namespace zexium::Features::App {

/// ルート機能の状態。子機能 project、packages 等は P7 以降で追加する（PLAN §6）。
struct State {
    bool started = false;
    Settings::State settings;
    std::optional<Destination> destination;

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string { return std::string{"started="} + (started ? "true" : "false") + " settings{" + settings.describe() + "} destination=" + std::to_string(static_cast<int>(kindOf(destination))); }
};

/// 環境設定画面が提示中ならその状態、それ以外は nullptr。戻り値は state の変更まで有効。
[[nodiscard]] inline auto systemSettingsOf(const State &state) -> const SystemSettings::State * { return state.destination.has_value() ? std::get_if<SystemSettings::State>(&*state.destination) : nullptr; }

/// バージョン情報画面が提示中ならその状態、それ以外は nullptr。戻り値は state の変更まで有効。
[[nodiscard]] inline auto aboutOf(const State &state) -> const About::State * { return state.destination.has_value() ? std::get_if<About::State>(&*state.destination) : nullptr; }

} // namespace zexium::Features::App
