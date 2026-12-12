#include <QHash>
#include <QMetaType>
#include <QString>
#include <QStringList>
#include <QVariantHash>
#include <QVariantList>
#include <cstdint>
#include <string>
#include <variant>
#include <zexium/tca/overloaded.hpp>
#include <zexium/ui/bindings/setting_convert.hpp>

namespace zexium::UI::Bindings {

namespace {

using Clients::SettingArray;
using Clients::SettingObject;
using Clients::SettingValue;

[[nodiscard]] auto fromInteger(qlonglong number) -> SettingValue {
    const std::int64_t integer = number;
    return SettingValue{integer};
}

[[nodiscard]] auto fromText(const QString &text) -> SettingValue { return SettingValue{text.toStdString()}; }

[[nodiscard]] auto fromList(const QVariantList &list) -> SettingValue {
    SettingArray array;
    array.reserve(static_cast<std::size_t>(list.size()));
    for (const QVariant &element : list)
        array.push_back(toSettingValue(element));
    return SettingValue{std::move(array)};
}

[[nodiscard]] auto fromStringList(const QStringList &list) -> SettingValue {
    SettingArray array;
    array.reserve(static_cast<std::size_t>(list.size()));
    for (const QString &element : list)
        array.push_back(fromText(element));
    return SettingValue{std::move(array)};
}

[[nodiscard]] auto fromHash(const QVariantHash &hash) -> SettingValue {
    SettingObject object;
    object.reserve(static_cast<std::size_t>(hash.size()));
    for (auto entry = hash.cbegin(); entry != hash.cend(); ++entry)
        object.emplace_back(entry.key().toStdString(), toSettingValue(entry.value()));
    return SettingValue{std::move(object)};
}

} // namespace

auto toVariant(const SettingValue &value) -> QVariant {
    return std::visit(Tca::Overloaded{
                          [](std::monostate) { return QVariant{}; },
                          [](bool flag) { return QVariant(flag); },
                          [](std::int64_t number) { return QVariant(qlonglong{number}); },
                          [](double number) { return QVariant(number); },
                          [](const std::string &text) { return QVariant(QString::fromStdString(text)); },
                          [](const SettingArray &array) {
                              QVariantList list;
                              list.reserve(static_cast<qsizetype>(array.size()));
                              for (const SettingValue &element : array)
                                  list.append(toVariant(element));
                              return QVariant(list);
                          },
                          [](const SettingObject &object) { return QVariant(toVariantMap(object)); },
                      },
                      value.storage());
}

auto toVariantMap(const SettingObject &object) -> QVariantMap {
    QVariantMap map;
    for (const auto &[key, value] : object)
        map.insert(QString::fromStdString(key), toVariant(value));
    return map;
}

auto toSettingValue(const QVariant &value) -> SettingValue {
    switch (value.typeId()) {
    case QMetaType::UnknownType:
    case QMetaType::Nullptr:
    case QMetaType::Void:
        return SettingValue{};
    case QMetaType::Bool:
        return SettingValue{value.toBool()};
    case QMetaType::Short:
    case QMetaType::UShort:
    case QMetaType::Int:
    case QMetaType::UInt:
    case QMetaType::Long:
    case QMetaType::ULong:
    case QMetaType::LongLong:
    case QMetaType::ULongLong:
        return fromInteger(value.toLongLong());
    case QMetaType::Float:
    case QMetaType::Double:
        return SettingValue{value.toDouble()};
    case QMetaType::QStringList:
        return fromStringList(value.toStringList());
    case QMetaType::QVariantList:
        return fromList(value.toList());
    case QMetaType::QVariantMap:
        return SettingValue{toSettingObject(value.toMap())};
    case QMetaType::QVariantHash:
        return fromHash(value.toHash());
    default:
        return fromText(value.toString());
    }
}

auto toSettingObject(const QVariantMap &map) -> SettingObject {
    SettingObject object;
    object.reserve(static_cast<std::size_t>(map.size()));
    for (auto entry = map.cbegin(); entry != map.cend(); ++entry)
        object.emplace_back(entry.key().toStdString(), toSettingValue(entry.value()));
    return object;
}

} // namespace zexium::UI::Bindings
