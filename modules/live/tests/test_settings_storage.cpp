#include <QFile>
#include <QTemporaryDir>
#include <QTest>
#include <cstdint>
#include <string>
#include <zexium/live/qt/settings_storage.hpp>

using namespace zexium::Clients;
using zexium::LiveQt::makeSettingsStorage;

class TestSettingsStorage : public QObject {
    Q_OBJECT

  private slots:
    void missingFileLoadsAsEmpty() {
        QTemporaryDir directory;
        QVERIFY(directory.isValid());
        const auto storage = makeSettingsStorage(directory.filePath(QStringLiteral("settings.json")));
        const auto loaded = storage.load();
        QVERIFY(loaded.has_value());
        QVERIFY(loaded->empty());
    }

    void saveThenLoadRoundTrips() {
        QTemporaryDir directory;
        QVERIFY(directory.isValid());
        const auto storage = makeSettingsStorage(directory.filePath(QStringLiteral("nested/settings.json")));

        SettingObject shortcuts;
        set(shortcuts, "project.new", SettingValue{"Ctrl+N"});
        SettingObject settings;
        set(settings, "theme", SettingValue{"Dark"});
        set(settings, "undoCount", SettingValue{std::int64_t{32}});
        set(settings, "textPaddingMultiplier", SettingValue{0.5});
        set(settings, "showConfirmOnClose", SettingValue{true});
        set(settings, "pluginPathsLV2", SettingValue{SettingArray{SettingValue{"/usr/lib/lv2"}, SettingValue{"lv2"}}});
        set(settings, "shortcuts", SettingValue{shortcuts});
        set(settings, "reserved", SettingValue{});

        const auto saved = storage.save(settings);
        QVERIFY(saved.has_value());
        const auto loaded = storage.load();
        QVERIFY(loaded.has_value());
        QCOMPARE(loaded->size(), settings.size());
        for (const auto &[key, value] : settings) {
            const SettingValue *actual = find(*loaded, key);
            QVERIFY2(actual != nullptr, key.c_str());
            QVERIFY2(*actual == value, key.c_str());
        }
    }

    void malformedFileReportsMalformed() {
        QTemporaryDir directory;
        QVERIFY(directory.isValid());
        const QString path = directory.filePath(QStringLiteral("settings.json"));
        QFile file{path};
        QVERIFY(file.open(QIODevice::WriteOnly));
        file.write("{ not json");
        file.close();

        const auto loaded = makeSettingsStorage(path).load();
        QVERIFY(!loaded.has_value());
        QCOMPARE(loaded.error().kind, SettingsStorageError::Kind::malformed);
    }

    void nonObjectTopLevelReportsMalformed() {
        QTemporaryDir directory;
        QVERIFY(directory.isValid());
        const QString path = directory.filePath(QStringLiteral("settings.json"));
        QFile file{path};
        QVERIFY(file.open(QIODevice::WriteOnly));
        file.write("[1, 2]");
        file.close();

        const auto loaded = makeSettingsStorage(path).load();
        QVERIFY(!loaded.has_value());
        QCOMPARE(loaded.error().kind, SettingsStorageError::Kind::malformed);
    }
};

QTEST_MAIN(TestSettingsStorage)
#include "test_settings_storage.moc"
