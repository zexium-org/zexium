#pragma once
#include <deque>
#include <functional>
#include <memory>
#include <utility>
#include <zexium/tca/effect_runner.hpp>
#include <zexium/tca/reducer.hpp>
#include <zexium/tca/scoped_store.hpp>

namespace zexium::Tca {

/// 状態保持と Effect 実行を担うランタイム。メインスレッド専用。コピー・ムーブ不可。
/// send() 中の再入（購読者からの send）は FIFO キューへ積み、現在の Action の処理後に順に処理する。
/// 破棄時に実行中の Effect を取り消し、以降の配送を止める。
template <Reducer R> class Store {
  public:
    using State = typename R::State;
    using Action = typename R::Action;

    Store(State initial, R reducer, Dependencies dependencies, Executor executor)
        : m_state(std::move(initial)), m_reducer(std::move(reducer)), m_dependencies(std::move(dependencies)), m_observers(std::make_shared<detail::ObserverList<State>>()), m_runner(std::move(executor), [this](Action action) { send(std::move(action)); }) {
    }

    ~Store() = default;
    Store(const Store &) = delete;
    auto operator=(const Store &) -> Store & = delete;
    Store(Store &&) = delete;
    auto operator=(Store &&) -> Store & = delete;

    [[nodiscard]] auto state() const noexcept -> const State & { return m_state; }

    void send(Action action) {
        m_queue.push_back(std::move(action));
        if (m_draining)
            return;
        m_draining = true;
        while (!m_queue.empty()) {
            Action next = std::move(m_queue.front());
            m_queue.pop_front();
            m_runner.start(m_reducer.reduce(m_state, std::move(next), m_dependencies));
            m_observers->notifyAll(m_state);
        }
        m_draining = false;
    }

    /// projector の結果が equal で変化したときだけ handler を呼ぶ。登録時点の値を基準とし、初回呼び出しはしない。
    template <class P, class H, class E = std::equal_to<>>
        requires std::invocable<const P &, const State &>
    [[nodiscard]] auto observe(P projector, H handler, E equal = {}) -> Subscription {
        return subscribe(detail::gate<State>(m_state, std::move(projector), std::move(handler), std::move(equal)));
    }

    /// 子 State への射影。Child は Action（variant）の選択肢にちょうど 1 つ含まれる。結果は Store より長く生存させない。
    template <ActionLike Child, StateLike ChildState> [[nodiscard]] auto scope(ChildState State::*member) -> ScopedStore<ChildState, Child> { return scoped().template scope<Child>(member); }

    /// 全体への射影。ルート State を読む View 層（WindowHost 等）へ渡す。結果は Store より長く生存させない。
    /// 寿命の証明: 返却された束縛は this を捕捉し、Store の生存中のみ使用される（本契約と scope() の契約）。
    [[nodiscard]] auto scoped() -> ScopedStore<State, Action> {
        return ScopedStore<State, Action>{typename ScopedStore<State, Action>::Binding{
            .read = [this]() -> const State & { return m_state; }, .send = [this](Action action) { send(std::move(action)); }, .subscribe = [this](std::function<void(const State &)> notify) { return subscribe(std::move(notify)); }}};
    }

  private:
    [[nodiscard]] auto subscribe(std::function<void(const State &)> notify) -> Subscription { return detail::ObserverList<State>::subscribe(m_observers, std::move(notify)); }

    State m_state;
    R m_reducer;
    Dependencies m_dependencies;
    std::shared_ptr<detail::ObserverList<State>> m_observers;
    std::deque<Action> m_queue;
    bool m_draining = false;
    detail::EffectRunner<Action> m_runner;
};

} // namespace zexium::Tca
