#pragma once
#include <QString>
#include <zexium/clients/settings_storage_client.hpp>

namespace zexium::LiveQt {

/// 設定ファイルの場所。実行ファイルと同じディレクトリの zexium_settings.json（ポータブル）が使用可能ならそれ、
/// 不可なら AppLocalDataLocation の settings.json。旧 SettingsManager と同一の規則・同一の JSON 形式。
/// QCoreApplication の生成後、applicationName の設定後に呼ぶ。
[[nodiscard]] auto resolveSettingsPath() -> QString;

/// JSON ファイル path を保存先とする SettingsStorageClient。
/// load: ファイル不在は空の設定、読み込み不能は ioFailed、JSON 不正は malformed。
/// save: 親ディレクトリを作成し、QSaveFile で原子的に置換する。
/// JSON は整数と実数を区別しない。整数値の実数（60.0）は読み込み時に整数となる。
[[nodiscard]] auto makeSettingsStorage(QString path) -> Clients::SettingsStorageClient;

} // namespace zexium::LiveQt
