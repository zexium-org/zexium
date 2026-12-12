#include <utility>
#include <zexium/clients/setting_value.hpp>
#include <zexium/features/system_settings/action.hpp>
#include <zexium/tca/action_path.hpp>
#include <zexium/ui/bindings/setting_convert.hpp>
#include <zexium/ui/bindings/system_settings_facade.hpp>

namespace zexium::UI {

namespace App = Features::App;
namespace SystemSettings = Features::SystemSettings;

namespace {

[[nodiscard]] auto draftOf(const App::State &state) -> Clients::SettingObject {
    const SystemSettings::State *editor = App::systemSettingsOf(state);
    return editor == nullptr ? Clients::SettingObject{} : editor->draft;
}

} // namespace

SystemSettingsFacade::SystemSettingsFacade(Store store, QObject *parent) : StoreFacade(parent), m_store(std::move(store)), m_draft(Bindings::toVariantMap(draftOf(m_store.state()))) {
    retain(m_store.observe(draftOf, [this](const Clients::SettingObject &draft) {
        m_draft = Bindings::toVariantMap(draft);
        emit draftChanged();
    }));
}

template <class Child> void SystemSettingsFacade::sendChild(Child child) const { m_store.send(Tca::EmbedAction<App::Action, SystemSettings::Action>{}(SystemSettings::Action{std::move(child)})); }

void SystemSettingsFacade::draftValueChanged(const QString &key, const QVariant &value) { sendChild(SystemSettings::DraftValueChanged{key.toStdString(), Bindings::toSettingValue(value)}); }

void SystemSettingsFacade::shortcutChanged(const QString &actionId, const QString &accelerator) { sendChild(SystemSettings::ShortcutChanged{actionId.toStdString(), accelerator.toStdString()}); }

void SystemSettingsFacade::pluginPathsEdited(const QString &format, const QString &text) { sendChild(SystemSettings::PluginPathsEdited{format.toStdString(), text.toStdString()}); }

void SystemSettingsFacade::reloadTapped() { sendChild(SystemSettings::ReloadTapped{}); }

void SystemSettingsFacade::applyTapped() { sendChild(SystemSettings::ApplyTapped{}); }

void SystemSettingsFacade::okTapped() { sendChild(SystemSettings::OkTapped{}); }

void SystemSettingsFacade::closeTapped() { sendChild(SystemSettings::CloseTapped{}); }

} // namespace zexium::UI
