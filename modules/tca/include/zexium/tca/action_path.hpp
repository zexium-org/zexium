#pragma once
#include <utility>
#include <zexium/tca/concepts.hpp>

namespace zexium::Tca {

/// 子 Action を親 Action（std::variant）の選択肢として包む。Child は Parent の選択肢にちょうど 1 つ含まれる。
template <ActionLike Parent, ActionLike Child> struct EmbedAction {
    [[nodiscard]] auto operator()(Child child) const -> Parent { return Parent{std::in_place_type<Child>, std::move(child)}; }
};

} // namespace zexium::Tca
