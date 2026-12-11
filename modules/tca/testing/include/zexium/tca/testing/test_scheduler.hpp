#pragma once
#include <algorithm>
#include <deque>
#include <map>
#include <utility>
#include <zexium/tca/executor.hpp>

namespace zexium::Tca::Testing {

/// 決定論的な Executor。spawn は呼び出し元で即時実行、post は FIFO、postAfter は仮想時刻で管理する。
/// 単一スレッド専用。executor() の戻り値は this を参照するため、これを使う Store より長く生存させる。
class TestScheduler {
  public:
    using Duration = Executor::Duration;

    TestScheduler() = default;
    ~TestScheduler() = default;
    TestScheduler(const TestScheduler &) = delete;
    auto operator=(const TestScheduler &) -> TestScheduler & = delete;
    TestScheduler(TestScheduler &&) = delete;
    auto operator=(TestScheduler &&) -> TestScheduler & = delete;

    [[nodiscard]] auto executor() -> Executor {
        return Executor{
            .spawn = [](Executor::Task task) { task(); },
            .post = [this](Executor::Task task) { m_ready.push_back(std::move(task)); },
            .postAfter = [this](Duration delay, Executor::Task task) { m_timers.emplace(m_now + delay, std::move(task)); },
        };
    }

    [[nodiscard]] auto now() const noexcept -> Duration { return m_now; }

    /// 実行可能な post 済みタスクを、空になるまで実行する。
    void runPending() {
        while (!m_ready.empty()) {
            Executor::Task task = std::move(m_ready.front());
            m_ready.pop_front();
            task();
        }
    }

    /// 仮想時刻を進め、期限に達したタイマを時刻順（同時刻は登録順）に実行する。各タイマの後に runPending() を行う。
    void advance(Duration duration) {
        const Duration target = m_now + duration;
        runPending();
        while (!m_timers.empty() && m_timers.begin()->first <= target) {
            auto timer = m_timers.extract(m_timers.begin());
            m_now = std::max(m_now, timer.key());
            timer.mapped()();
            runPending();
        }
        m_now = target;
    }

  private:
    Duration m_now{};
    std::deque<Executor::Task> m_ready;
    std::multimap<Duration, Executor::Task> m_timers;
};

} // namespace zexium::Tca::Testing
