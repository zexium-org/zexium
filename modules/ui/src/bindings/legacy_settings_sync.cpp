#include <QString>
#include <QVariant>
#include <string>
#include <utility>
#include <zexium/legacy/settings_manager.hpp>
#include <zexium/ui/bindings/legacy_settings_sync.hpp>
#include <zexium/ui/bindings/setting_convert.hpp>

namespace zexium::UI {

namespace Settings = Features::Settings;

LegacySettingsSync::LegacySettingsSync(SettingsStore store) {
    Core::SettingsManager &manager = Core::SettingsManager::instance();
    manager.replaceSnapshot(Bindings::toVariantMap(store.state().values));
    m_subscription = store.observe([](const Settings::State &state) { return state.values; }, [](const Clients::SettingObject &values) { Core::SettingsManager::instance().replaceSnapshot(Bindings::toVariantMap(values)); });
    manager.setWriteSink([store = std::move(store)](const QString &key, const QVariant &value) { store.send(Settings::Action{Settings::ValueChanged{key.toStdString(), Bindings::toSettingValue(value)}}); });
}

LegacySettingsSync::~LegacySettingsSync() { Core::SettingsManager::instance().setWriteSink({}); }

} // namespace zexium::UI
