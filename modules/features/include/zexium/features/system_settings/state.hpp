#pragma once
#include <string>
#include <zexium/clients/setting_value.hpp>

namespace zexium::Features::SystemSettings {

/// 環境設定画面の状態。draft は編集中の設定全体で、確定（適用、OK）するまで Settings::State へ反映しない。
struct State {
    Clients::SettingObject draft;

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string { return "draft=" + std::to_string(draft.size()); }
};

} // namespace zexium::Features::SystemSettings
