#pragma once
#include <QString>
#include <zexium/features/app/action.hpp>
#include <zexium/features/app/state.hpp>
#include <zexium/tca/scoped_store.hpp>
#include <zexium/ui/bindings/store_facade.hpp>

namespace zexium::UI {

/// バージョン情報画面の射影と操作。QML のコンテキストプロパティ AboutFacade。画面が提示中でなければ空文字列。
class AboutFacade : public StoreFacade {
    Q_OBJECT
    Q_PROPERTY(QString version READ version NOTIFY changed)
    Q_PROPERTY(QString codename READ codename NOTIFY changed)

  public:
    using Store = Tca::ScopedStore<Features::App::State, Features::App::Action>;

    explicit AboutFacade(Store store, QObject *parent = nullptr);

    [[nodiscard]] auto version() const -> QString;
    [[nodiscard]] auto codename() const -> QString;

    Q_INVOKABLE void closeTapped();

  signals:
    void changed();

  private:
    Store m_store;
};

} // namespace zexium::UI
