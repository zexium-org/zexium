#pragma once
#include <QObject>
#include <QThreadPool>
#include <zexium/clients/scheduler.hpp>

namespace zexium::LiveQt {

/// Qt イベントループと QThreadPool による Scheduler の所有者。メインスレッドで生成・破棄する。QCoreApplication より先に破棄する。
/// 破棄順の契約: scheduler() の値を使う Store を先に破棄する。Store の破棄が実行中 Effect を取り消し、
/// 本クラスの破棄が補助スレッドの完了を待つ。取り消しを確認しないブロッキング処理は破棄を遅延させる。
class QtScheduler {
  public:
    QtScheduler();
    ~QtScheduler();
    QtScheduler(const QtScheduler &) = delete;
    auto operator=(const QtScheduler &) -> QtScheduler & = delete;
    QtScheduler(QtScheduler &&) = delete;
    auto operator=(QtScheduler &&) -> QtScheduler & = delete;

    /// 3 操作は this を参照する。返却値は本オブジェクトより長く使用してはならない。
    [[nodiscard]] auto scheduler() -> Clients::Scheduler;

  private:
    QObject m_context;
    QThreadPool m_pool;
};

} // namespace zexium::LiveQt
