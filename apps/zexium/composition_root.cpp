#include "composition_root.hpp"
#include <QDebug>
#include <QString>
#include <zexium/features/settings/defaults.hpp>
#include <zexium/live/qt/environment.hpp>
#include <zexium/live/qt/settings_storage.hpp>
#include <zexium/live/system/playback_clock.hpp>

namespace zexium::Application {

namespace {

/// 本番 Dependencies。登録する Client は features が使用する全種類（PLAN §4.2 clients）。
[[nodiscard]] auto makeLiveDependencies(const Clients::Scheduler &scheduler, const Clients::SettingsStorageClient &settingsStorage) -> Tca::Dependencies {
    return Tca::Dependencies{}.with(scheduler).with(LiveSystem::makePlaybackClock()).with(settingsStorage);
}

/// 初期状態。設定は既定値へ保存値を重ねる。読み込み失敗は既定値で起動し、警告を出力する。
[[nodiscard]] auto makeInitialState(const Clients::SettingsStorageClient &settingsStorage) -> Features::App::State {
    Features::App::State state;
    state.settings = Features::Settings::initialState(LiveQt::makeEnvironment(), settingsStorage.load());
    if (state.settings.failure)
        qWarning() << "設定の読み込みに失敗しました。既定値を使用します:" << QString::fromStdString(state.settings.failure->detail);
    return state;
}

} // namespace

CompositionRoot::CompositionRoot()
    : m_settingsStorage(LiveQt::makeSettingsStorage(LiveQt::resolveSettingsPath())), m_store(makeInitialState(m_settingsStorage), Features::App::Feature{}, makeLiveDependencies(m_scheduler.scheduler(), m_settingsStorage), m_scheduler.scheduler()) {}

} // namespace zexium::Application
