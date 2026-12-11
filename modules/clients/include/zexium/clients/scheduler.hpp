#pragma once
#include <zexium/clients/unimplemented.hpp>
#include <zexium/tca/executor.hpp>

namespace zexium::Clients {

/// Store の実行基盤 Client（PLAN R6）。型は Tca::Executor。
/// 本番: LiveQt::QtScheduler。テスト: Tca::Testing::TestScheduler::executor()。
/// 合成ルートは同一値を Store と Dependencies の双方へ渡す。
using Scheduler = Tca::Executor;

/// 3 操作とも呼び出し時に異常終了する Scheduler。
[[nodiscard]] inline auto unimplementedScheduler() -> Scheduler {
    return Scheduler{
        .spawn = unimplemented<decltype(Scheduler::spawn)>("Scheduler.spawn"),
        .post = unimplemented<decltype(Scheduler::post)>("Scheduler.post"),
        .postAfter = unimplemented<decltype(Scheduler::postAfter)>("Scheduler.postAfter"),
    };
}

} // namespace zexium::Clients
