#pragma once
#include <optional>
#include <string>
#include <zexium/clients/setting_value.hpp>
#include <zexium/clients/settings_storage_client.hpp>

namespace zexium::Features::Settings {

/// 保存処理の進行。保存は同時に 1 件だけ走らせ、実行中の追加要求は 1 件に畳む（古い内容が新しい内容を上書きする競合の防止）。
enum class SavePhase { idle, inFlight, inFlightWithPending };

/// 設定の状態。values は既定値と保存値を合成した全設定。キーが "_" で始まる値は実行時専用で保存しない。
struct State {
    Clients::SettingObject values;
    SavePhase savePhase = SavePhase::idle;
    /// 直近の読み込みまたは保存の失敗。次の保存成功で消える。
    std::optional<Clients::SettingsStorageError> failure{};

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string { return "values=" + std::to_string(values.size()) + " savePhase=" + std::to_string(static_cast<int>(savePhase)) + " failure=" + (failure.has_value() ? failure->detail : std::string{"none"}); }
};

} // namespace zexium::Features::Settings
