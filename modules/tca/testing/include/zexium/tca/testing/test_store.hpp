#pragma once
#include <concepts>
#include <deque>
#include <functional>
#include <string>
#include <utility>
#include <zexium/tca/effect_runner.hpp>
#include <zexium/tca/reducer.hpp>
#include <zexium/tca/testing/test_scheduler.hpp>

namespace zexium::Tca::Testing {

/// State::describe() -> string を持つ型は、不一致メッセージに状態の内容を含める（PLAN K8）。
template <class S>
concept Describable = requires(const S &state) {
    { state.describe() } -> std::convertible_to<std::string>;
};

/// 網羅的テストストア（PLAN T9）。Effect 由来の Action は receive() が受けるまで Reducer に渡さない。
/// 失敗条件: 期待外の State 変化、期待と異なる受信 Action、未受信 Action を残した send/finish、実行中 Effect を残した finish。
/// 失敗は onFailure へ報告し、実行は継続する（State は実測値へ再同期）。破棄時に finish() を呼ぶ。
template <Reducer R>
    requires std::equality_comparable<typename R::Action>
class TestStore {
  public:
    using State = typename R::State;
    using Action = typename R::Action;
    /// 直前の期待 State を、期待する次の State へ書き換える。
    using Expectation = std::function<void(State &)>;
    using FailureHandler = std::function<void(const std::string &)>;

    TestStore(State initial, R reducer, Dependencies dependencies, TestScheduler &scheduler, FailureHandler onFailure)
        : m_state(initial), m_expected(std::move(initial)), m_reducer(std::move(reducer)), m_dependencies(std::move(dependencies)), m_scheduler(scheduler), m_onFailure(std::move(onFailure)),
          m_runner(scheduler.executor(), [this](Action action) { m_received.push_back(std::move(action)); }) {}

    ~TestStore() { finish(); }
    TestStore(const TestStore &) = delete;
    auto operator=(const TestStore &) -> TestStore & = delete;
    TestStore(TestStore &&) = delete;
    auto operator=(TestStore &&) -> TestStore & = delete;

    [[nodiscard]] auto state() const noexcept -> const State & { return m_state; }

    void send(Action action, const Expectation &expect = {}) {
        if (!m_received.empty())
            fail(std::to_string(m_received.size()) + " received action(s) must be handled by receive() before send()");
        step(std::move(action), expect);
    }

    void receive(const Action &expected, const Expectation &expect = {}) {
        m_scheduler.runPending();
        if (m_received.empty()) {
            fail("receive() found no pending action");
            return;
        }
        Action actual = std::move(m_received.front());
        m_received.pop_front();
        if (!(actual == expected))
            fail("received action differs: expected alternative " + std::to_string(expected.index()) + ", actual alternative " + std::to_string(actual.index()));
        step(std::move(actual), expect);
    }

    void advance(Executor::Duration duration) { m_scheduler.advance(duration); }

    void finish() {
        if (m_finished)
            return;
        m_finished = true;
        m_scheduler.runPending();
        if (!m_received.empty())
            fail(std::to_string(m_received.size()) + " received action(s) were not handled by receive()");
        if (m_runner.inFlight() != 0)
            fail(std::to_string(m_runner.inFlight()) + " effect(s) are still running");
    }

  private:
    void step(Action action, const Expectation &expect) {
        m_runner.start(m_reducer.reduce(m_state, std::move(action), m_dependencies));
        m_scheduler.runPending();
        if (expect)
            expect(m_expected);
        if (!(m_expected == m_state))
            fail(mismatchMessage());
        m_expected = m_state;
    }

    [[nodiscard]] auto mismatchMessage() const -> std::string {
        if constexpr (Describable<State>)
            return "state mismatch\n  expected: " + std::string(m_expected.describe()) + "\n  actual:   " + std::string(m_state.describe());
        else
            return "state mismatch (define State::describe() for details)";
    }

    void fail(const std::string &message) const { m_onFailure(message); }

    State m_state;
    State m_expected;
    R m_reducer;
    Dependencies m_dependencies;
    TestScheduler &m_scheduler;
    FailureHandler m_onFailure;
    std::deque<Action> m_received;
    bool m_finished = false;
    detail::EffectRunner<Action> m_runner;
};

} // namespace zexium::Tca::Testing
