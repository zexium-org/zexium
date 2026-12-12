#include <utility>
#include <zexium/legacy/settings_manager.hpp>

namespace zexium::Core {

auto SettingsManager::instance() -> SettingsManager & {
    static SettingsManager instance;
    return instance;
}

SettingsManager::SettingsManager(QObject *parent) : QObject(parent) {}

void SettingsManager::replaceSnapshot(const QVariantMap &snapshot) {
    if (m_settings == snapshot)
        return;
    m_settings = snapshot;
    emit settingsChanged();
}

void SettingsManager::setWriteSink(WriteSink sink) { m_writeSink = std::move(sink); }

void SettingsManager::setValue(const QString &key, const QVariant &value) {
    if (m_settings.value(key) == value)
        return;
    if (m_writeSink) {
        m_writeSink(key, value);
        return;
    }
    m_settings.insert(key, value);
    emit settingsChanged();
}

auto SettingsManager::value(const QString &key, const QVariant &defaultValue) const -> QVariant { return m_settings.value(key, defaultValue); }

auto SettingsManager::shortcuts() const -> QVariantMap { return m_settings.value(QStringLiteral("shortcuts")).toMap(); }

auto SettingsManager::shortcut(const QString &actionId, const QString &fallbackValue) const -> QString {
    const QString value = shortcuts().value(actionId, fallbackValue).toString();
    return value.isEmpty() ? fallbackValue : value;
}

} // namespace zexium::Core
