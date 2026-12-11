#pragma once
#include <concepts>
#include <utility>
#include <zexium/tca/concepts.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Tca {

/// reduce は State を直接変更して Effect を返す。例外を投げない（noexcept）ことが要件。
/// 時刻・乱数・I/O・スレッドは Dependencies 経由の Effect のみ（PLAN T3）。
template <class R>
concept Reducer = requires {
    typename R::State;
    typename R::Action;
} && StateLike<typename R::State> && ActionLike<typename R::Action> && requires(const R &reducer, typename R::State &state, typename R::Action action, const Dependencies &dependencies) {
    { reducer.reduce(state, std::move(action), dependencies) } noexcept -> std::same_as<Effect<typename R::Action>>;
};

} // namespace zexium::Tca
