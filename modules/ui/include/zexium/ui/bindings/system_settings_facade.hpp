#pragma once
#include <QString>
#include <QVariant>
#include <QVariantMap>
#include <zexium/features/app/action.hpp>
#include <zexium/features/app/state.hpp>
#include <zexium/tca/scoped_store.hpp>
#include <zexium/ui/bindings/store_facade.hpp>

namespace zexium::UI {

/// 環境設定画面の射影と操作。QML のコンテキストプロパティ SystemSettingsFacade。
/// draft: 編集中の設定全体。画面が提示中でなければ空。確定は applyTapped、okTapped のみ。
class SystemSettingsFacade : public StoreFacade {
    Q_OBJECT
    Q_PROPERTY(QVariantMap draft READ draft NOTIFY draftChanged)

  public:
    using Store = Tca::ScopedStore<Features::App::State, Features::App::Action>;

    explicit SystemSettingsFacade(Store store, QObject *parent = nullptr);

    [[nodiscard]] auto draft() const -> QVariantMap { return m_draft; }

    Q_INVOKABLE void draftValueChanged(const QString &key, const QVariant &value);
    Q_INVOKABLE void shortcutChanged(const QString &actionId, const QString &accelerator);
    Q_INVOKABLE void pluginPathsEdited(const QString &format, const QString &text);
    Q_INVOKABLE void reloadTapped();
    Q_INVOKABLE void applyTapped();
    Q_INVOKABLE void okTapped();
    Q_INVOKABLE void closeTapped();

  signals:
    void draftChanged();

  private:
    template <class Child> void sendChild(Child child) const;

    Store m_store;
    QVariantMap m_draft;
};

} // namespace zexium::UI
