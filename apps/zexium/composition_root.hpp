#pragma once
#include <zexium/clients/settings_storage_client.hpp>
#include <zexium/features/app/feature.hpp>
#include <zexium/live/qt/qt_scheduler.hpp>
#include <zexium/tca/store.hpp>

namespace zexium::Application {

/// 本番依存（live 実装）を束ね、ルート Store を所有する唯一の場所（PLAN T6、シングルトン禁止）。
/// QCoreApplication の生成後、applicationName の設定後にメインスレッドで構築する。QCoreApplication より先に破棄する。
/// 構築時に設定ファイルを同期的に読み、Store の初期状態へ反映する（起動直後の同期読み取り側が、非同期の読み込み完了を待たずに値を得るため）。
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
    Clients::SettingsStorageClient m_settingsStorage;
    RootStore m_store;
};

} // namespace zexium::Application
