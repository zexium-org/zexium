#pragma once
#include <zexium/features/media/action.hpp>
#include <zexium/features/media/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::Media {

/// メディアの Reducer。調査は MediaClient（Dependencies）経由の Effect のみ。実装は src/media/media_feature.cpp。
struct Feature {
    using State = Media::State;
    using Action = Media::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::Media
