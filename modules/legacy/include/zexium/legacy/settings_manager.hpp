#pragma once
#include <QObject>
#include <QString>
#include <QVariant>
#include <QVariantMap>
#include <functional>

namespace zexium::Core {

/// 旧設定サービス。設定の所有者は Store（Features::Settings）。本クラスは Store の値の読み取りミラーで、
/// 既定値、永続化、検証を持たない。旧 C++ 呼び出し側と QML の読み取り経路を移行完了まで維持する（PLAN §17）。
/// 値の複製と書き込みの転送は UI::LegacySettingsSync が行う。移行完了時に本クラスを削除する。
class SettingsManager : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantMap settings READ settings NOTIFY settingsChanged)

  public:
    /// 書き込みの転送先。設定時、setValue は値を保持せず転送する（保持は replaceSnapshot 経由）。
    using WriteSink = std::function<void(const QString &key, const QVariant &value)>;

    static SettingsManager &instance();

    QVariantMap settings() const { return m_settings; }

    /// 転送先が無ければ（テスト等）、ミラーへ直接保持して通知する。値が同じなら何もしない。
    Q_INVOKABLE void setValue(const QString &key, const QVariant &value);
    Q_INVOKABLE QVariant value(const QString &key, const QVariant &defaultValue = QVariant()) const;
    Q_INVOKABLE QVariantMap shortcuts() const;
    Q_INVOKABLE QString shortcut(const QString &actionId, const QString &fallbackValue = QString()) const;

    /// Store の値でミラー全体を置換する。内容が変わったときだけ settingsChanged を発行する。
    void replaceSnapshot(const QVariantMap &snapshot);
    void setWriteSink(WriteSink sink);

  signals:
    void settingsChanged();

  private:
    explicit SettingsManager(QObject *parent = nullptr);

    QVariantMap m_settings;
    WriteSink m_writeSink;
};

} // namespace zexium::Core
