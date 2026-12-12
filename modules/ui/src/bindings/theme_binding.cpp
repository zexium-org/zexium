#include <QGuiApplication>
#include <QStyleHints>
#include <Qt>
#include <zexium/features/settings/theme.hpp>
#include <zexium/ui/bindings/theme_binding.hpp>

namespace zexium::UI {

namespace {

namespace Settings = Features::Settings;

[[nodiscard]] auto colorSchemeOf(Settings::Theme theme) -> Qt::ColorScheme {
    switch (theme) {
    case Settings::Theme::dark:
        return Qt::ColorScheme::Dark;
    case Settings::Theme::light:
        return Qt::ColorScheme::Light;
    case Settings::Theme::system:
        break;
    }
    return Qt::ColorScheme::Unknown;
}

void apply(Settings::Theme theme) { QGuiApplication::styleHints()->setColorScheme(colorSchemeOf(theme)); }

} // namespace

ThemeBinding::ThemeBinding(const SettingsStore &store) {
    apply(Settings::theme(store.state()));
    m_subscription = store.observe([](const Settings::State &state) { return Settings::theme(state); }, apply);
}

} // namespace zexium::UI
