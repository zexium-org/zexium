#include <utility>
#include <zexium/features/about/action.hpp>
#include <zexium/tca/action_path.hpp>
#include <zexium/ui/bindings/about_facade.hpp>

namespace zexium::UI {

namespace App = Features::App;
namespace About = Features::About;

AboutFacade::AboutFacade(Store store, QObject *parent) : StoreFacade(parent), m_store(std::move(store)) {
    retain(m_store.observe([](const App::State &state) { return App::aboutOf(state) == nullptr ? About::State{} : *App::aboutOf(state); }, [this](const About::State &) { emit changed(); }));
}

auto AboutFacade::version() const -> QString {
    const About::State *about = App::aboutOf(m_store.state());
    return about == nullptr ? QString{} : QString::fromStdString(about->version);
}

auto AboutFacade::codename() const -> QString {
    const About::State *about = App::aboutOf(m_store.state());
    return about == nullptr ? QString{} : QString::fromStdString(about->codename);
}

void AboutFacade::closeTapped() { m_store.send(Tca::EmbedAction<App::Action, About::Action>{}(About::Action{About::CloseTapped{}})); }

} // namespace zexium::UI
