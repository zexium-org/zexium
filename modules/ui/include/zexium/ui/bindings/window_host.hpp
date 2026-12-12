#pragma once
#include <QObject>
#include <QPointer>
#include <QQmlEngine>
#include <QQuickWindow>
#include <zexium/features/app/action.hpp>
#include <zexium/features/app/destination.hpp>
#include <zexium/features/app/state.hpp>
#include <zexium/tca/observation.hpp>
#include <zexium/tca/scoped_store.hpp>

namespace zexium::UI {

/// ルート State の destination を観測し、対応する QML ウィンドウを開閉する View 側のホスト（PLAN T8、§9）。
/// 提示中の画面は 1 つ。画面が変わると前のウィンドウを閉じて破棄し、新しいウィンドウを生成する。
/// ユーザ操作でウィンドウが隠れたら DestinationDismissed を送る。位置と大きさは閉じる時とアプリ終了時に
/// WindowGeometryRecorded として記録し、生成時に復元する。
/// engine と store が指す Store より先に破棄する。メインスレッド専用。
class WindowHost final : public QObject {
  public:
    using Store = Tca::ScopedStore<Features::App::State, Features::App::Action>;

    WindowHost(QQmlEngine &engine, Store store, QObject *parent = nullptr);
    ~WindowHost() override;
    WindowHost(const WindowHost &) = delete;
    auto operator=(const WindowHost &) -> WindowHost & = delete;
    WindowHost(WindowHost &&) = delete;
    auto operator=(WindowHost &&) -> WindowHost & = delete;

  private:
    void present(Features::App::DestinationKind kind);
    void open(Features::App::DestinationKind kind);
    void close();
    void recordGeometry();
    void dismissIfPresenting(const QQuickWindow *window);

    QQmlEngine &m_engine;
    Store m_store;
    QPointer<QQuickWindow> m_window;
    Features::App::DestinationKind m_kind = Features::App::DestinationKind::none;
    Tca::Subscription m_subscription;
};

} // namespace zexium::UI
