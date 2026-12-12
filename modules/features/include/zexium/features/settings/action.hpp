#pragma once
#include <string>
#include <variant>
#include <zexium/clients/setting_value.hpp>
#include <zexium/clients/settings_storage_client.hpp>
#include <zexium/features/settings/window_geometry.hpp>

namespace zexium::Features::Settings {

/// 1 件の設定値が変更された（旧 SettingsManager::setValue の経路）。
struct ValueChanged {
    std::string key;
    Clients::SettingValue value;
    friend auto operator==(const ValueChanged &, const ValueChanged &) -> bool = default;
};

/// 編集中の設定が確定された。draft の各キーを現在値へ上書きする。実行時専用キー（"_" 始まり）は無視する。
struct DraftApplied {
    Clients::SettingObject draft;
    friend auto operator==(const DraftApplied &, const DraftApplied &) -> bool = default;
};

struct WindowGeometryRecorded {
    std::string windowId;
    WindowGeometry geometry;
    friend auto operator==(const WindowGeometryRecorded &, const WindowGeometryRecorded &) -> bool = default;
};

struct SaveFinished {
    friend auto operator==(const SaveFinished &, const SaveFinished &) -> bool = default;
};

struct SaveFailed {
    Clients::SettingsStorageError error;
    friend auto operator==(const SaveFailed &, const SaveFailed &) -> bool = default;
};

using Action = std::variant<ValueChanged, DraftApplied, WindowGeometryRecorded, SaveFinished, SaveFailed>;

} // namespace zexium::Features::Settings
