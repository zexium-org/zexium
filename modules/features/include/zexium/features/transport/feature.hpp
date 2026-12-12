#pragma once
#include <zexium/features/transport/action.hpp>
#include <zexium/features/transport/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::Transport {

/// 再生の Reducer。時刻は PlaybackClock Client（Dependencies）経由の Effect のみ。実装は src/transport/transport_feature.cpp。
struct Feature {
    using State = Transport::State;
    using Action = Transport::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::Transport
