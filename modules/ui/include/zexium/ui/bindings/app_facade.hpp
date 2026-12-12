#pragma once
#include <zexium/features/app/action.hpp>
#include <zexium/features/app/state.hpp>
#include <zexium/tca/scoped_store.hpp>
#include <zexium/ui/bindings/store_facade.hpp>

namespace zexium::UI {

/// ルート機能のメニュー操作。QML のコンテキストプロパティ AppFacade。
class AppFacade : public StoreFacade {
    Q_OBJECT

  public:
    using Store = Tca::ScopedStore<Features::App::State, Features::App::Action>;

    explicit AppFacade(Store store, QObject *parent = nullptr);

    Q_INVOKABLE void aboutMenuTapped();
    Q_INVOKABLE void systemSettingsMenuTapped();

  private:
    Store m_store;
};

} // namespace zexium::UI
