#include <QApplication>
#include <QDir>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QSplashScreen>
#include <QTimer>
#include <QTranslator>
#include <QUrl>

#include "composition_root.hpp"

#include <zexium/core/version.hpp>
#include <zexium/legacy/effect_registry.hpp>
#include <zexium/legacy/package_manager.hpp>
#include <zexium/legacy/settings_manager.hpp>
#include <zexium/legacy/video_encoder.hpp>
#include <zexium/ui/compute_effect.hpp>
#include <zexium/ui/video_frame_provider.hpp>
#include <zexium/ui/video_frame_store.hpp>

#include <zexium/ui/bindings/about_facade.hpp>
#include <zexium/ui/bindings/app_facade.hpp>
#include <zexium/ui/bindings/legacy_settings_sync.hpp>
#include <zexium/ui/bindings/system_settings_facade.hpp>
#include <zexium/ui/bindings/theme_binding.hpp>
#include <zexium/ui/bindings/window_host.hpp>
#include <zexium/ui/bridge/core_bridge.hpp>
#include <zexium/ui/timeline_controller.hpp>
#include <zexium/ui/window_manager.hpp>
#include <zexium/ui/workspace.hpp>

#include <zexium/engine/plugin/audio_plugin_manager.hpp>
#include <zexium/features/app/action.hpp>
#include <zexium/features/app/state.hpp>
#include <zexium/features/settings/action.hpp>
#include <zexium/script/mod_engine.hpp>

extern "C" {
#include <libavutil/log.h>
}

using namespace zexium;

static void zexium_ffmpeg_log_callback(void *ptr, int level, const char *fmt, va_list vl) {
    char line[1024];
    va_list vl_copy;
    va_copy(vl_copy, vl);
    vsnprintf(line, sizeof(line), fmt, vl_copy);
    va_end(vl_copy);
    if (strstr(line, "Late SEI is not implemented") != nullptr)
        return;
    av_log_default_callback(ptr, level, fmt, vl);
}

void setupQmlEngine(QQmlApplicationEngine &engine, UI::AppFacade &appFacade, UI::AboutFacade &aboutFacade, UI::SystemSettingsFacade &systemSettingsFacade) {
    QQuickStyle::setFallbackStyle(QStringLiteral("Fusion"));

    qmlRegisterType<Core::VideoEncoder>("zexium.Core", 1, 0, "VideoEncoder");
    qmlRegisterType<UI::Effects::ComputeEffect>("zexium", 1, 0, "ComputeEffect");
    qmlRegisterUncreatableType<UI::TimelineController>("zexium.UI", 1, 0, "TimelineController", "Managed by C++");
    qmlRegisterSingletonInstance<UI::CoreBridge>("zexium.UI", 1, 0, "CoreBridge", &UI::CoreBridge::instance());

    auto *ctx = engine.rootContext();
    ctx->setContextProperty(QStringLiteral("SettingsManager"), &Core::SettingsManager::instance());
    ctx->setContextProperty(QStringLiteral("AppFacade"), &appFacade);
    ctx->setContextProperty(QStringLiteral("AboutFacade"), &aboutFacade);
    ctx->setContextProperty(QStringLiteral("SystemSettingsFacade"), &systemSettingsFacade);
    ctx->setContextProperty(QStringLiteral("zexiumVersion"), QString::fromUtf8(VERSION_STRING));
    ctx->setContextProperty(QStringLiteral("PackageManager"), &Core::PackageManager::instance());
    ctx->setContextProperty(QStringLiteral("WindowManager"), static_cast<QObject *>(&UI::WindowManager::instance()));

    QString assetDir = QCoreApplication::applicationDirPath();
    const QString macResourceDir = QDir(assetDir + QStringLiteral("/../Resources")).canonicalPath();
    if (!macResourceDir.isEmpty()) {
        assetDir = macResourceDir;
    } else if (assetDir.endsWith(QStringLiteral("/bin"))) {
        assetDir.chop(4);
    }
    ctx->setContextProperty(QStringLiteral("zexiumAssetUrl"), QUrl::fromLocalFile(assetDir).toString());
}

auto main(int argc, char *argv[]) -> int {
    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    QApplication::setApplicationName(QStringLiteral("zexium"));

    Application::CompositionRoot root;
    auto &store = root.store();
    store.send(Features::App::AppStarted{});
    const auto settingsStore = store.scope<Features::Settings::Action>(&Features::App::State::settings);
    UI::LegacySettingsSync settingsSync{settingsStore};
    UI::ThemeBinding themeBinding{settingsStore};
    UI::AppFacade appFacade{store.scoped()};
    UI::AboutFacade aboutFacade{store.scoped()};
    UI::SystemSettingsFacade systemSettingsFacade{store.scoped()};
    av_log_set_callback(zexium_ffmpeg_log_callback);
    QApplication::setWindowIcon(QIcon(QStringLiteral(":/assets/icon.svg")));

    const QString appDir = QApplication::applicationDirPath();
    QString resourceDir = QDir(appDir + QStringLiteral("/../Resources")).canonicalPath();
    if (resourceDir.isEmpty()) {
        resourceDir = appDir;
    }

    QTranslator translator;
    if (translator.load(QLocale::system(), QStringLiteral("zexium"), QStringLiteral("_"), resourceDir + QStringLiteral("/i18n"))) {
        app.installTranslator(&translator);
    }

    auto &settings = Core::SettingsManager::instance();

    int splashSize = settings.value(QStringLiteral("splashSize"), 128).toInt();
    QSplashScreen splash(QIcon(QStringLiteral(":/assets/splash.svg")).pixmap(splashSize, splashSize));
    splash.show();

    QQmlApplicationEngine engine;
    setupQmlEngine(engine, appFacade, aboutFacade, systemSettingsFacade);
    UI::WindowHost windowHost{engine, store.scoped()};

    auto *videoFrameStore = new Core::VideoFrameStore(&app);
    engine.addImageProvider(QStringLiteral("videoFrame"), new Core::VideoFrameProvider(videoFrameStore));
    engine.rootContext()->setContextProperty(QStringLiteral("videoFrameStore"), videoFrameStore);

    auto *workspace = new UI::Workspace(&app);
    workspace->setVideoFrameStore(videoFrameStore);
    engine.rootContext()->setContextProperty(QStringLiteral("Workspace"), workspace);

    auto &modEngine = Scripting::ModEngine::instance();
    QObject::connect(workspace, &UI::Workspace::currentTimelineChanged, [&]() {
        if (workspace->currentTimeline()) {
            modEngine.registerController(workspace->currentTimeline());
            UI::WindowManager::instance().spawnInitialWindows(&engine);
        }
    });

    QTimer luaTimer;
    QObject::connect(&luaTimer, &QTimer::timeout, [&]() { modEngine.onUpdate(); });
    luaTimer.start(settings.value(QStringLiteral("luaHookIntervalMs"), 16).toInt());

    QTimer::singleShot(10, [&]() {
        modEngine.initialize(nullptr);
        modEngine.loadPlugins();

        auto &sm = Core::SettingsManager::instance();

        auto loadRegistry = [&](const QString &key) {
            if (sm.value(QStringLiteral("pluginEnable") + key, true).toBool()) {
                const QStringList paths = sm.value(QStringLiteral("pluginPaths") + key).toStringList();
                const QDir appDir(QCoreApplication::applicationDirPath());
                QString resPath = QDir(appDir.absolutePath() + QStringLiteral("/../Resources")).canonicalPath();
                const QDir resDir(resPath.isEmpty() ? appDir.absolutePath() : resPath);

                for (const QString &path : paths) {
                    if (!path.isEmpty()) {
                        QString absolutePath = QDir::isAbsolutePath(path) ? path : resDir.absoluteFilePath(path);
                        if (QFile::exists(absolutePath)) {
                            Core::EffectRegistry::instance().loadEffectsFromDirectory(absolutePath);
                        }
                    }
                }
            }
        };

        loadRegistry(QStringLiteral("Effects"));
        loadRegistry(QStringLiteral("Objects"));

        QObject::connect(&Engine::Plugin::AudioPluginManager::instance(), &Engine::Plugin::AudioPluginManager::pluginsReady, &app, [&]() {
            UI::WindowManager::instance().showLauncher(&engine);
            splash.finish(nullptr);
        });
        Engine::Plugin::AudioPluginManager::instance().initialize();
    });

    return app.exec();
}
