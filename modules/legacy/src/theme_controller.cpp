#include <QGuiApplication>
#include <QStyleHints>
#include <zexium/legacy/settings_manager.hpp>
#include <zexium/legacy/theme_controller.hpp>

namespace zexium::Core {

auto ThemeController::instance() -> ThemeController & {
    static ThemeController inst;
    return inst;
}

ThemeController::ThemeController(QObject *parent) : QObject(parent) {
    m_theme = SettingsManager::instance().value(QStringLiteral("theme"), "System").toString();
    applyTheme();
}

auto ThemeController::theme() const -> QString { return m_theme; }

void ThemeController::setTheme(const QString &theme) {
    if (m_theme == theme) {
        return;
    }

    m_theme = theme;
    SettingsManager::instance().setValue(QStringLiteral("theme"), theme);
    applyTheme();
    emit themeChanged();
}

void ThemeController::applyTheme() {
    if (m_theme == QStringLiteral("Dark")) {
        QGuiApplication::styleHints()->setColorScheme(Qt::ColorScheme::Dark);
    } else if (m_theme == QStringLiteral("Light")) {
        QGuiApplication::styleHints()->setColorScheme(Qt::ColorScheme::Light);
    } else {
        QGuiApplication::styleHints()->setColorScheme(Qt::ColorScheme::Unknown);
    }
}

} // namespace zexium::Core
