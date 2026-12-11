#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonParseError>
#include <QJsonValue>
#include <QSaveFile>
#include <QStandardPaths>
#include <cmath>
#include <cstdint>
#include <expected>
#include <string>
#include <utility>
#include <variant>
#include <zexium/live/qt/settings_storage.hpp>

namespace zexium::LiveQt {

namespace {

using Clients::SettingArray;
using Clients::SettingObject;
using Clients::SettingsStorageError;
using Clients::SettingValue;
using ErrorKind = SettingsStorageError::Kind;

/// 2^53。これ以下の絶対値の整数値は double で厳密に表現できる。
constexpr double maxExactInteger = 9007199254740992.0;

template <class... Ts> struct Overloaded : Ts... {
    using Ts::operator()...;
};
template <class... Ts> Overloaded(Ts...) -> Overloaded<Ts...>;

[[nodiscard]] auto failure(ErrorKind kind, const QString &detail) -> std::unexpected<SettingsStorageError> { return std::unexpected{SettingsStorageError{.kind = kind, .detail = detail.toStdString()}}; }

[[nodiscard]] auto fromNumber(double number) -> SettingValue {
    if (std::abs(number) <= maxExactInteger && std::trunc(number) == number)
        return static_cast<std::int64_t>(number);
    return number;
}

[[nodiscard]] auto fromJson(const QJsonValue &json) -> SettingValue;

[[nodiscard]] auto fromObject(const QJsonObject &json) -> SettingObject {
    SettingObject object;
    object.reserve(static_cast<std::size_t>(json.size()));
    for (auto entry = json.begin(); entry != json.end(); ++entry)
        object.emplace_back(entry.key().toStdString(), fromJson(entry.value()));
    return object;
}

[[nodiscard]] auto fromJson(const QJsonValue &json) -> SettingValue {
    switch (json.type()) {
    case QJsonValue::Bool:
        return json.toBool();
    case QJsonValue::Double:
        return fromNumber(json.toDouble());
    case QJsonValue::String:
        return json.toString().toStdString();
    case QJsonValue::Array: {
        SettingArray array;
        for (const QJsonValue &element : json.toArray())
            array.push_back(fromJson(element));
        return array;
    }
    case QJsonValue::Object:
        return fromObject(json.toObject());
    case QJsonValue::Null:
    case QJsonValue::Undefined:
        break;
    }
    return {};
}

[[nodiscard]] auto toJson(const SettingValue &value) -> QJsonValue;

[[nodiscard]] auto toObject(const SettingObject &object) -> QJsonObject {
    QJsonObject json;
    for (const auto &[key, value] : object)
        json.insert(QString::fromStdString(key), toJson(value));
    return json;
}

[[nodiscard]] auto toJson(const SettingValue &value) -> QJsonValue {
    return std::visit(Overloaded{
                          [](std::monostate) -> QJsonValue { return QJsonValue{QJsonValue::Null}; },
                          [](bool flag) -> QJsonValue { return flag; },
                          [](std::int64_t number) -> QJsonValue { return qint64{number}; },
                          [](double number) -> QJsonValue { return number; },
                          [](const std::string &text) -> QJsonValue { return QString::fromStdString(text); },
                          [](const SettingArray &array) -> QJsonValue {
                              QJsonArray json;
                              for (const SettingValue &element : array)
                                  json.append(toJson(element));
                              return json;
                          },
                          [](const SettingObject &object) -> QJsonValue { return toObject(object); },
                      },
                      value.storage());
}

[[nodiscard]] auto load(const QString &path) -> Clients::SettingsStorageClient::Result {
    QFile file{path};
    if (!file.exists())
        return SettingObject{};
    if (!file.open(QIODevice::ReadOnly))
        return failure(ErrorKind::ioFailed, file.errorString());
    QJsonParseError parseError;
    const QJsonDocument document = QJsonDocument::fromJson(file.readAll(), &parseError);
    if (parseError.error != QJsonParseError::NoError)
        return failure(ErrorKind::malformed, parseError.errorString());
    if (!document.isObject())
        return failure(ErrorKind::malformed, QStringLiteral("top-level value is not an object"));
    return fromObject(document.object());
}

[[nodiscard]] auto save(const QString &path, const SettingObject &settings) -> std::expected<void, SettingsStorageError> {
    if (!QDir{}.mkpath(QFileInfo{path}.absolutePath()))
        return failure(ErrorKind::ioFailed, QStringLiteral("cannot create directory for ") + path);
    QSaveFile file{path};
    if (!file.open(QIODevice::WriteOnly))
        return failure(ErrorKind::ioFailed, file.errorString());
    file.write(QJsonDocument{toObject(settings)}.toJson());
    if (!file.commit())
        return failure(ErrorKind::ioFailed, file.errorString());
    return {};
}

} // namespace

auto resolveSettingsPath() -> QString {
    const QString applicationDir = QCoreApplication::applicationDirPath();
    const QFileInfo portable{applicationDir + QLatin1String("/zexium_settings.json")};
    if (portable.exists() ? portable.isWritable() : QFileInfo{applicationDir}.isWritable())
        return portable.filePath();
    return QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation) + QLatin1String("/settings.json");
}

auto makeSettingsStorage(QString path) -> Clients::SettingsStorageClient {
    return Clients::SettingsStorageClient{
        .load = [path] { return load(path); },
        .save = [path = std::move(path)](const SettingObject &settings) { return save(path, settings); },
    };
}

} // namespace zexium::LiveQt
