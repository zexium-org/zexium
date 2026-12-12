#include <utility>
#include <zexium/ui/bindings/app_facade.hpp>

namespace zexium::UI {

namespace App = Features::App;

AppFacade::AppFacade(Store store, QObject *parent) : StoreFacade(parent), m_store(std::move(store)) {}

void AppFacade::aboutMenuTapped() { m_store.send(App::Action{App::AboutMenuTapped{}}); }

void AppFacade::systemSettingsMenuTapped() { m_store.send(App::Action{App::SystemSettingsMenuTapped{}}); }

} // namespace zexium::UI
