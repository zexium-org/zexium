#include <QTest>
#include <zexium/live/qt/environment.hpp>

using zexium::LiveQt::makeEnvironment;

class TestEnvironment : public QObject {
    Q_OBJECT

  private slots:
    void variableReturnsSetValue() {
        qputenv("ZEXIUM_TEST_ENVIRONMENT_VALUE", "alpha:beta");
        const auto value = makeEnvironment().variable("ZEXIUM_TEST_ENVIRONMENT_VALUE");
        QVERIFY(value.has_value());
        QCOMPARE(QString::fromStdString(*value), QStringLiteral("alpha:beta"));
        qunsetenv("ZEXIUM_TEST_ENVIRONMENT_VALUE");
    }

    void variableTreatsUnsetAndEmptyAsAbsent() {
        qunsetenv("ZEXIUM_TEST_ENVIRONMENT_VALUE");
        QVERIFY(!makeEnvironment().variable("ZEXIUM_TEST_ENVIRONMENT_VALUE").has_value());
        qputenv("ZEXIUM_TEST_ENVIRONMENT_VALUE", "");
        QVERIFY(!makeEnvironment().variable("ZEXIUM_TEST_ENVIRONMENT_VALUE").has_value());
        qunsetenv("ZEXIUM_TEST_ENVIRONMENT_VALUE");
    }

    void homeDirectoryAndSeparatorAreProvided() {
        const auto environment = makeEnvironment();
        QVERIFY(!environment.homeDirectory().empty());
        QVERIFY(environment.listSeparator == ':' || environment.listSeparator == ';');
    }
};

QTEST_MAIN(TestEnvironment)
#include "test_environment.moc"
