#pragma once
#include <zexium/clients/environment_client.hpp>
#include <zexium/clients/settings_storage_client.hpp>
#include <zexium/features/settings/state.hpp>

namespace zexium::Features::Settings {

/// 既定の設定全体。プラグイン探索パスの既定は環境変数、ホームディレクトリ、相対名、システム標準の順（重複は先頭を残す）。旧 SettingsManager と同一の内容。
[[nodiscard]] auto defaultSettings(const Clients::EnvironmentClient &environment) -> Clients::SettingObject;

/// Store の初期状態。既定値へ保存値を重ねる。"shortcuts" は既定のキーを残してキー単位で合成し、他のキーは置換する。
/// 読み込みに失敗した場合は既定値のみとし、State::failure に失敗を記録する。
[[nodiscard]] auto initialState(const Clients::EnvironmentClient &environment, Clients::SettingsStorageClient::Result loaded) -> State;

} // namespace zexium::Features::Settings
