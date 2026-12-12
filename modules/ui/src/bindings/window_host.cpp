#include <QCoreApplication>
#include <QDebug>
#include <QQmlComponent>
#include <QUrl>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <zexium/features/settings/action.hpp>
#include <zexium/features/settings/window_geometry.hpp>
#include <zexium/ui/bindings/window_host.hpp>

namespace zexium::UI {

namespace App = Features::App;
namespace Settings = Features::Settings;

namespace {

/// 画面の種類ごとの QML、保存キー、既定の位置と大きさ（旧 WindowManager の値）。id は旧保存形式 windowGeometry_<id> と一致させる。
struct WindowSpec {
    std::string_view id;
    const char *url;
    Settings::WindowGeometry fallback;
};

[[nodiscard]] auto specOf(App::DestinationKind kind) -> std::optional<WindowSpec> {
    switch (kind) {
    case App::DestinationKind::about:
        return WindowSpec{"about", "qrc:/qt/qml/zexium/ui/qml/AboutWindow.qml", {.x = 400, .y = 300, .width = 400, .height = 250}};
    case App::DestinationKind::systemSettings:
        return WindowSpec{"systemSettings", "qrc:/qt/qml/zexium/ui/qml/SystemSettingsWindow.qml", {.x = 200, .y = 200, .width = 600, .height = 500}};
    case App::DestinationKind::none:
        break;
    }
    return std::nullopt;
}

} // namespace

WindowHost::WindowHost(QQmlEngine &engine, Store store, QObject *parent) : QObject(parent), m_engine(engine), m_store(std::move(store)) {
    connect(QCoreApplication::instance(), &QCoreApplication::aboutToQuit, this, [this] { recordGeometry(); });
    present(App::kindOf(m_store.state().destination));
    m_subscription = m_store.observe([](const App::State &state) { return App::kindOf(state.destination); }, [this](App::DestinationKind kind) { present(kind); });
}

WindowHost::~WindowHost() { delete m_window.data(); }

void WindowHost::present(App::DestinationKind kind) {
    close();
    if (kind != App::DestinationKind::none)
        open(kind);
}

void WindowHost::open(App::DestinationKind kind) {
    const std::optional<WindowSpec> spec = specOf(kind);
    if (!spec)
        return;
    QQmlComponent component(&m_engine, QUrl(QString::fromLatin1(spec->url)));
    std::unique_ptr<QObject> created{component.status() == QQmlComponent::Ready ? component.create() : nullptr};
    auto *window = qobject_cast<QQuickWindow *>(created.get());
    if (window == nullptr) {
        qWarning() << "WindowHost: cannot create" << spec->url << component.errorString();
        m_store.send(App::Action{App::DestinationDismissed{}});
        return;
    }
    created.release();
    const Settings::WindowGeometry geometry = Settings::windowGeometry(m_store.state().settings, spec->id).value_or(spec->fallback);
    window->resize(geometry.width, geometry.height);
    window->setPosition(geometry.x, geometry.y);
    if (geometry.maximized)
        window->setVisibility(QWindow::Maximized);
    connect(window, &QWindow::visibleChanged, this, [this, window](bool visible) {
        if (!visible)
            dismissIfPresenting(window);
    });
    m_window = window;
    m_kind = kind;
    window->show();
    window->raise();
    window->requestActivate();
}

void WindowHost::close() {
    QQuickWindow *window = m_window.data();
    if (window == nullptr)
        return;
    recordGeometry();
    m_window.clear();
    m_kind = App::DestinationKind::none;
    window->hide();
    window->deleteLater();
}

void WindowHost::recordGeometry() {
    const QQuickWindow *window = m_window.data();
    const std::optional<WindowSpec> spec = specOf(m_kind);
    if (window == nullptr || !spec)
        return;
    const Settings::WindowGeometry geometry{.x = window->x(), .y = window->y(), .width = window->width(), .height = window->height(), .maximized = window->visibility() == QWindow::Maximized};
    m_store.send(App::Action{Settings::Action{Settings::WindowGeometryRecorded{std::string{spec->id}, geometry}}});
}

void WindowHost::dismissIfPresenting(const QQuickWindow *window) {
    if (m_window.data() == window)
        m_store.send(App::Action{App::DestinationDismissed{}});
}

} // namespace zexium::UI
