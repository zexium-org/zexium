#pragma once
#include <QVariant>
#include <QVariantMap>
#include <zexium/clients/setting_value.hpp>

namespace zexium::UI::Bindings {

/// SettingValue と QVariant の相互変換（PLAN §9: 変換は bindings に集約）。
/// SettingValue → QVariant: 整数は qlonglong、配列は QVariantList、オブジェクトは QVariantMap（キー順は失われる）。
[[nodiscard]] auto toVariant(const Clients::SettingValue &value) -> QVariant;
[[nodiscard]] auto toVariantMap(const Clients::SettingObject &object) -> QVariantMap;

/// QVariant → SettingValue: 無効値は null、整数型は int64、QStringList と QVariantList は配列、QVariantMap と QVariantHash はオブジェクト。
/// 上記以外の型は文字列表現へ変換する。
[[nodiscard]] auto toSettingValue(const QVariant &value) -> Clients::SettingValue;
[[nodiscard]] auto toSettingObject(const QVariantMap &map) -> Clients::SettingObject;

} // namespace zexium::UI::Bindings
