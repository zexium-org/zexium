#pragma once
#include <functional>
#include <optional>
#include <tuple>
#include <utility>
#include <variant>
#include <vector>
#include <zexium/tca/action_path.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Tca {

/// 関数オブジェクトから作る Reducer。
template <StateLike S, ActionLike A, class F>
    requires std::invocable<const F &, S &, A, const Dependencies &> && std::same_as<std::invoke_result_t<const F &, S &, A, const Dependencies &>, Effect<A>>
class Reduce {
  public:
    using State = S;
    using Action = A;
    explicit Reduce(F function) : m_function(std::move(function)) {}
    [[nodiscard]] auto reduce(S &state, A action, const Dependencies &dependencies) const noexcept -> Effect<A> { return std::invoke(m_function, state, std::move(action), dependencies); }

  private:
    F m_function;
};

template <StateLike S, ActionLike A, class F> [[nodiscard]] auto reduce(F function) -> Reduce<S, A, F> { return Reduce<S, A, F>{std::move(function)}; }

/// 同一 State・Action の Reducer を宣言順に実行し、Effect を並行合成する。
template <Reducer First, Reducer... Rest>
    requires((std::same_as<typename First::State, typename Rest::State> && std::same_as<typename First::Action, typename Rest::Action>) && ...)
class CombineReducers {
  public:
    using State = typename First::State;
    using Action = typename First::Action;
    explicit CombineReducers(First first, Rest... rest) : m_reducers(std::move(first), std::move(rest)...) {}
    [[nodiscard]] auto reduce(State &state, Action action, const Dependencies &dependencies) const noexcept -> Effect<Action> {
        std::vector<Effect<Action>> effects;
        effects.reserve(1 + sizeof...(Rest));
        std::apply([&](const auto &...reducers) { (effects.push_back(reducers.reduce(state, action, dependencies)), ...); }, m_reducers);
        return Effect<Action>::merge(std::move(effects));
    }

  private:
    std::tuple<First, Rest...> m_reducers;
};

template <Reducer First, Reducer... Rest> [[nodiscard]] auto combine(First first, Rest... rest) -> CombineReducers<First, Rest...> { return CombineReducers<First, Rest...>{std::move(first), std::move(rest)...}; }

/// 親 State のメンバへ子 Reducer を接続する。子 Action は親 Action（variant）の選択肢として含まれる。
template <ActionLike PA, StateLike PS, Reducer Child> class Scope {
  public:
    using State = PS;
    using Action = PA;
    using ChildAction = typename Child::Action;
    Scope(typename Child::State PS::*member, Child child) : m_member(member), m_child(std::move(child)) {}
    [[nodiscard]] auto reduce(PS &state, PA action, const Dependencies &dependencies) const noexcept -> Effect<PA> {
        auto *const childAction = std::get_if<ChildAction>(&action);
        if (childAction == nullptr)
            return Effect<PA>::none();
        return m_child.reduce(state.*m_member, std::move(*childAction), dependencies).template map<PA>(EmbedAction<PA, ChildAction>{});
    }

  private:
    typename Child::State PS::*m_member;
    Child m_child;
};

template <ActionLike PA, StateLike PS, StateLike CS, Reducer Child>
    requires std::same_as<CS, typename Child::State>
[[nodiscard]] auto scope(CS PS::*member, Child child) -> Scope<PA, PS, Child> {
    return Scope<PA, PS, Child>{member, std::move(child)};
}

/// optional な子 State に子 Reducer を接続する。子 State が空の間、子 Action は無視する。
template <ActionLike PA, StateLike PS, Reducer Child> class IfLet {
  public:
    using State = PS;
    using Action = PA;
    using ChildAction = typename Child::Action;
    IfLet(std::optional<typename Child::State> PS::*member, Child child) : m_member(member), m_child(std::move(child)) {}
    [[nodiscard]] auto reduce(PS &state, PA action, const Dependencies &dependencies) const noexcept -> Effect<PA> {
        auto *const childAction = std::get_if<ChildAction>(&action);
        auto &slot = state.*m_member;
        if (childAction == nullptr || !slot.has_value())
            return Effect<PA>::none();
        return m_child.reduce(*slot, std::move(*childAction), dependencies).template map<PA>(EmbedAction<PA, ChildAction>{});
    }

  private:
    std::optional<typename Child::State> PS::*m_member;
    Child m_child;
};

template <ActionLike PA, StateLike PS, StateLike CS, Reducer Child>
    requires std::same_as<CS, typename Child::State>
[[nodiscard]] auto ifLet(std::optional<CS> PS::*member, Child child) -> IfLet<PA, PS, Child> {
    return IfLet<PA, PS, Child>{member, std::move(child)};
}

/// optional な Destination（std::variant）のうち、子 State を保持している間だけ子 Reducer を接続する（PLAN T8）。
/// Destination が空、または別の選択肢を保持している間、子 Action は無視する。Child::State は Destination の選択肢にちょうど 1 つ含まれる。
template <ActionLike PA, StateLike PS, class Destination, Reducer Child>
    requires detail::IsVariant<Destination>
class Presents {
  public:
    using State = PS;
    using Action = PA;
    using ChildAction = typename Child::Action;
    Presents(std::optional<Destination> PS::*member, Child child) : m_member(member), m_child(std::move(child)) {}
    [[nodiscard]] auto reduce(PS &state, PA action, const Dependencies &dependencies) const noexcept -> Effect<PA> {
        auto *const childAction = std::get_if<ChildAction>(&action);
        auto &slot = state.*m_member;
        if (childAction == nullptr || !slot.has_value())
            return Effect<PA>::none();
        auto *const childState = std::get_if<typename Child::State>(&*slot);
        if (childState == nullptr)
            return Effect<PA>::none();
        return m_child.reduce(*childState, std::move(*childAction), dependencies).template map<PA>(EmbedAction<PA, ChildAction>{});
    }

  private:
    std::optional<Destination> PS::*m_member;
    Child m_child;
};

template <ActionLike PA, StateLike PS, class Destination, Reducer Child>
    requires detail::IsVariant<Destination>
[[nodiscard]] auto presents(std::optional<Destination> PS::*member, Child child) -> Presents<PA, PS, Destination, Child> {
    return Presents<PA, PS, Destination, Child>{member, std::move(child)};
}

} // namespace zexium::Tca
