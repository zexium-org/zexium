#include <QSignalSpy>
#include <QTest>
#include <cstdint>
#include <expected>
#include <zexium/features/settings/feature.hpp>
#include <zexium/legacy/settings_manager.hpp>
#include <zexium/tca/store.hpp>
#include <zexium/tca/testing/test_scheduler.hpp>
#include <zexium/ui/bindings/legacy_settings_sync.hpp>

using namespace zexium;
namespace Settings = Features::Settings;

class TestLegacySettingsSync : public QObject {
    Q_OBJECT

  private slots:
    void cleanup() { Core::SettingsManager::instance().replaceSnapshot({}); }

    void publishesInitialValuesAndStoreChanges() {
        Settings::State initial;
        Clients::set(initial.values, "undoCount", Clients::SettingValue{std::int64_t{32}});
        Tca::Testing::TestScheduler scheduler;
        Tca::Store<Settings::Feature> store{initial, Settings::Feature{}, Tca::Dependencies{}, scheduler.executor()};
        UI::LegacySettingsSync sync{store.scoped()};
        QCOMPARE(Core::SettingsManager::instance().value(QStringLiteral("undoCount")).toInt(), 32);

        QSignalSpy spy(&Core::SettingsManager::instance(), &Core::SettingsManager::settingsChanged);
        store.send(Settings::Action{Settings::ValueChanged{"_runtime_projectSampleRate", Clients::SettingValue{std::int64_t{44100}}}});
        QCOMPARE(Core::SettingsManager::instance().value(QStringLiteral("_runtime_projectSampleRate")).toInt(), 44100);
        QCOMPARE(spy.count(), 1);
    }

    void legacyWritesAreProcessedByTheStore() {
        Tca::Testing::TestScheduler scheduler;
        Tca::Store<Settings::Feature> store{Settings::State{}, Settings::Feature{}, Tca::Dependencies{}, scheduler.executor()};
        UI::LegacySettingsSync sync{store.scoped()};
        Core::SettingsManager::instance().setValue(QStringLiteral("_runtime_flag"), true);
        QVERIFY(Clients::find(store.state().values, "_runtime_flag") != nullptr);
        QVERIFY(Core::SettingsManager::instance().value(QStringLiteral("_runtime_flag")).toBool());
    }

    void destructionDetachesTheWriteSink() {
        Tca::Testing::TestScheduler scheduler;
        Tca::Store<Settings::Feature> store{Settings::State{}, Settings::Feature{}, Tca::Dependencies{}, scheduler.executor()};
        {
            UI::LegacySettingsSync sync{store.scoped()};
        }
        Core::SettingsManager::instance().setValue(QStringLiteral("_runtime_detached"), 1);
        QVERIFY(Clients::find(store.state().values, "_runtime_detached") == nullptr);
        QCOMPARE(Core::SettingsManager::instance().value(QStringLiteral("_runtime_detached")).toInt(), 1);
    }
};

QTEST_MAIN(TestLegacySettingsSync)
#include "test_legacy_settings_sync.moc"
