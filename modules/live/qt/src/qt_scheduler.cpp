#include <QMetaObject>
#include <QTimer>
#include <algorithm>
#include <chrono>
#include <limits>
#include <memory>
#include <utility>
#include <zexium/live/qt/qt_scheduler.hpp>

namespace zexium::LiveQt {

namespace {

using Task = Clients::Scheduler::Task;

/// move-only の Task を、コピー可能な呼び出し可能オブジェクトへ包む（Qt の API 要件）。各 Task は 1 回だけ実行される。
[[nodiscard]] auto shareable(Task task) {
    return [shared = std::make_shared<Task>(std::move(task))] { (*shared)(); };
}

/// 切り上げたミリ秒。負値は 0、int の上限を超える値は上限へ丸める。
[[nodiscard]] auto toMilliseconds(Clients::Scheduler::Duration delay) -> int {
    const auto count = std::chrono::ceil<std::chrono::milliseconds>(delay).count();
    return static_cast<int>(std::clamp<std::chrono::milliseconds::rep>(count, 0, std::numeric_limits<int>::max()));
}

} // namespace

QtScheduler::QtScheduler() = default;

QtScheduler::~QtScheduler() { m_pool.waitForDone(); }

/// 寿命の証明（3 操作が捕捉する this について）:
///  - 補助スレッド上の呼び出し（spawn したタスクの post）: ~QtScheduler が m_context の破棄前に waitForDone() で全タスクの完了を待つ。
///  - メインスレッド上の呼び出し（post、postAfter の実行）: m_context 宛のキュー済み呼び出しとタイマは、m_context の破棄で実行されず破棄される。
///  - 破棄後に残る Executor の複製は、呼び出されない（Store の破棄で RunnerCore が close 済みのため新規処理を開始しない）。
auto QtScheduler::scheduler() -> Clients::Scheduler {
    return Clients::Scheduler{
        .spawn = [this](Task task) { m_pool.start(shareable(std::move(task))); },
        .post = [this](Task task) { QMetaObject::invokeMethod(&m_context, shareable(std::move(task)), Qt::QueuedConnection); },
        .postAfter = [this](Clients::Scheduler::Duration delay, Task task) { QTimer::singleShot(toMilliseconds(delay), &m_context, shareable(std::move(task))); },
    };
}

} // namespace zexium::LiveQt
