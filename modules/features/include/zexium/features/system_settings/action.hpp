#pragma once
#include <string>
#include <variant>
#include <zexium/clients/setting_value.hpp>

namespace zexium::Features::SystemSettings {

struct DraftValueChanged {
    std::string key;
    Clients::SettingValue value;
    friend auto operator==(const DraftValueChanged &, const DraftValueChanged &) -> bool = default;
};

struct ShortcutChanged {
    std::string actionId;
    std::string accelerator;
    friend auto operator==(const ShortcutChanged &, const ShortcutChanged &) -> bool = default;
};

/// プラグイン形式（"LV2" 等）の探索パス欄が編集された。text は 1 行 1 パス。空行と前後の空白は無視する。
struct PluginPathsEdited {
    std::string format;
    std::string text;
    friend auto operator==(const PluginPathsEdited &, const PluginPathsEdited &) -> bool = default;
};

/// 以下 4 件は親（App）が処理する。本 Reducer は何も変更しない。
struct ReloadTapped {
    friend auto operator==(const ReloadTapped &, const ReloadTapped &) -> bool = default;
};
struct ApplyTapped {
    friend auto operator==(const ApplyTapped &, const ApplyTapped &) -> bool = default;
};
struct OkTapped {
    friend auto operator==(const OkTapped &, const OkTapped &) -> bool = default;
};
struct CloseTapped {
    friend auto operator==(const CloseTapped &, const CloseTapped &) -> bool = default;
};

using Action = std::variant<DraftValueChanged, ShortcutChanged, PluginPathsEdited, ReloadTapped, ApplyTapped, OkTapped, CloseTapped>;

} // namespace zexium::Features::SystemSettings
