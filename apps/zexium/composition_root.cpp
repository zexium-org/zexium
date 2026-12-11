#include "composition_root.hpp"
#include <zexium/live/qt/settings_storage.hpp>
#include <zexium/live/system/playback_clock.hpp>

namespace zexium::Application {

namespace {

/// 本番 Dependencies。登録する Client は features が使用する全種類（PLAN §4.2 clients）。
[[nodiscard]] auto makeLiveDependencies(const Clients::Scheduler &scheduler) -> Tca::Dependencies { return Tca::Dependencies{}.with(scheduler).with(LiveSystem::makePlaybackClock()).with(LiveQt::makeSettingsStorage(LiveQt::resolveSettingsPath())); }

} // namespace

CompositionRoot::CompositionRoot() : m_store(Features::App::State{}, Features::App::Feature{}, makeLiveDependencies(m_scheduler.scheduler()), m_scheduler.scheduler()) {}

} // namespace zexium::Application
