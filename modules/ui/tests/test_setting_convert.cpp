#include <QTest>
#include <cstdint>
#include <zexium/ui/bindings/setting_convert.hpp>

using namespace zexium::Clients;
using namespace zexium::UI::Bindings;

class TestSettingConvert : public QObject {
    Q_OBJECT

  private slots:
    void scalarsRoundTrip() {
        QCOMPARE(toSettingValue(toVariant(SettingValue{true})), SettingValue{true});
        QCOMPARE(toSettingValue(toVariant(SettingValue{std::int64_t{8192}})), SettingValue{std::int64_t{8192}});
        QCOMPARE(toSettingValue(toVariant(SettingValue{0.5})), SettingValue{0.5});
        QCOMPARE(toSettingValue(toVariant(SettingValue{std::string{"Dark"}})), SettingValue{std::string{"Dark"}});
        QVERIFY(toSettingValue(toVariant(SettingValue{})) == SettingValue{});
    }

    void integerTypesBecomeInt64() {
        QCOMPARE(toSettingValue(QVariant(32)), SettingValue{std::int64_t{32}});
        QCOMPARE(toSettingValue(QVariant(qlonglong{108000})), SettingValue{std::int64_t{108000}});
    }

    void stringListBecomesArrayOfStrings() {
        const SettingValue value = toSettingValue(QVariant(QStringList{QStringLiteral("a"), QStringLiteral("b")}));
        const SettingArray expected{SettingValue{std::string{"a"}}, SettingValue{std::string{"b"}}};
        QVERIFY(value == SettingValue{expected});
        QCOMPARE(toVariant(value).toStringList(), (QStringList{QStringLiteral("a"), QStringLiteral("b")}));
    }

    void nestedMapRoundTripsAsObject() {
        const QVariantMap map{{QStringLiteral("x"), 1}, {QStringLiteral("shortcuts"), QVariantMap{{QStringLiteral("project.new"), QStringLiteral("Ctrl+N")}}}};
        const SettingObject object = toSettingObject(map);
        QCOMPARE(toVariantMap(object), (QVariantMap{{QStringLiteral("x"), qlonglong{1}}, {QStringLiteral("shortcuts"), QVariantMap{{QStringLiteral("project.new"), QStringLiteral("Ctrl+N")}}}}));
    }
};

QTEST_MAIN(TestSettingConvert)
#include "test_setting_convert.moc"
