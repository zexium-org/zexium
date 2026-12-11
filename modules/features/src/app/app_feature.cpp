#include <utility>
#include <variant>
#include <zexium/features/app/feature.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::App {

static_assert(Tca::Reducer<Feature>);

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &) const noexcept -> Tca::Effect<Action> {
    std::visit([&state](const AppStarted &) { state.started = true; }, std::move(action));
    return Tca::Effect<Action>::none();
}

} // namespace zexium::Features::App
