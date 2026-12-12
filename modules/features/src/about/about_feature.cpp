#include <zexium/features/about/feature.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::About {

static_assert(Tca::Reducer<Feature>);

auto Feature::reduce(State &, Action, const Tca::Dependencies &) const noexcept -> Tca::Effect<Action> { return Tca::Effect<Action>::none(); }

} // namespace zexium::Features::About
