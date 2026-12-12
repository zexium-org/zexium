#include <QSignalSpy>
#include <QTest>
#include <zexium/legacy/settings_manager.hpp>

using namespace zexium::Core;

class TestSettingsManager : public QObject {
    Q_OBJECT

  private slots:
    void cleanup() {
        SettingsManager::instance().setWriteSink({});
        SettingsManager::instance().replaceSnapshot({});
    }

    void missingKeyReturnsDefault() { QCOMPARE(SettingsManager::instance().value(QStringLiteral("_test.missing"), QStringLiteral("fallback")).toString(), QStringLiteral("fallback")); }

    void replaceSnapshotPublishesValuesAndEmitsOnce() {
        QSignalSpy spy(&SettingsManager::instance(), &SettingsManager::settingsChanged);
        SettingsManager::instance().replaceSnapshot({{QStringLiteral("undoCount"), 32}});
        QCOMPARE(SettingsManager::instance().value(QStringLiteral("undoCount")).toInt(), 32);
        QCOMPARE(spy.count(), 1);
    }

    void replaceSnapshotWithSameContentDoesNotEmit() {
        SettingsManager::instance().replaceSnapshot({{QStringLiteral("undoCount"), 32}});
        QSignalSpy spy(&SettingsManager::instance(), &SettingsManager::settingsChanged);
        SettingsManager::instance().replaceSnapshot({{QStringLiteral("undoCount"), 32}});
        QCOMPARE(spy.count(), 0);
    }

    void setValueWithoutSinkStoresAndEmits() {
        QSignalSpy spy(&SettingsManager::instance(), &SettingsManager::settingsChanged);
        SettingsManager::instance().setValue(QStringLiteral("_test.integer"), 42);
        SettingsManager::instance().setValue(QStringLiteral("_test.integer"), 42);
        QCOMPARE(SettingsManager::instance().value(QStringLiteral("_test.integer")).toInt(), 42);
        QCOMPARE(spy.count(), 1);
    }

    void setValueWithSinkForwardsWithoutStoring() {
        QString forwardedKey;
        QVariant forwardedValue;
        SettingsManager::instance().setWriteSink([&](const QString &key, const QVariant &value) {
            forwardedKey = key;
            forwardedValue = value;
        });
        SettingsManager::instance().setValue(QStringLiteral("undoCount"), 7);
        QCOMPARE(forwardedKey, QStringLiteral("undoCount"));
        QCOMPARE(forwardedValue.toInt(), 7);
        QVERIFY(!SettingsManager::instance().value(QStringLiteral("undoCount")).isValid());
    }

    void shortcutReadsSnapshotAndFallsBack() {
        SettingsManager::instance().replaceSnapshot({{QStringLiteral("shortcuts"), QVariantMap{{QStringLiteral("project.save"), QStringLiteral("Ctrl+S")}, {QStringLiteral("edit.cut"), QString{}}}}});
        QCOMPARE(SettingsManager::instance().shortcut(QStringLiteral("project.save"), QStringLiteral("fallback")), QStringLiteral("Ctrl+S"));
        QCOMPARE(SettingsManager::instance().shortcut(QStringLiteral("edit.cut"), QStringLiteral("Ctrl+X")), QStringLiteral("Ctrl+X"));
        QCOMPARE(SettingsManager::instance().shortcut(QStringLiteral("_nonexistent.action"), QStringLiteral("None")), QStringLiteral("None"));
        QCOMPARE(SettingsManager::instance().shortcuts().size(), 2);
    }
};

QTEST_MAIN(TestSettingsManager)
#include "test_settings_manager.moc"
