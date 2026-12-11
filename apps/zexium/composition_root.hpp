#pragma once
#include <zexium/features/app/feature.hpp>
#include <zexium/live/qt/qt_scheduler.hpp>
#include <zexium/tca/store.hpp>

namespace zexium::Application {

/// 本番依存（live 実装）を束ね、ルート Store を所有する唯一の場所（PLAN T6、シングルトン禁止）。
/// QCoreApplication の生成後、applicationName の設定後にメインスレッドで構築する。QCoreApplication より先に破棄する。
class CompositionRoot {
  public:
    using RootStore = Tca::Store<Features::App::Feature>;

    CompositionRoot();
    ~CompositionRoot() = default;
    CompositionRoot(const CompositionRoot &) = delete;
    auto operator=(const CompositionRoot &) -> CompositionRoot & = delete;
    CompositionRoot(CompositionRoot &&) = delete;
    auto operator=(CompositionRoot &&) -> CompositionRoot & = delete;

    [[nodiscard]] auto store() noexcept -> RootStore & { return m_store; }

  private:
    LiveQt::QtScheduler m_scheduler;
    RootStore m_store;
};

} // namespace zexium::Application
