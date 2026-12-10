#include <zexium/ui/text_rasterizer.hpp>
#include <QTest>

using namespace zexium::UI;

class TestTextRasterizer : public QObject {
    Q_OBJECT

  private slots:
    void emptyTextYieldsValidImage() {
        TextStyle style;
        style.text = QString();
        const QImage image = rasterizeText(style);
        QVERIFY(!image.isNull());
        QCOMPARE(image.format(), QImage::Format_RGBA8888_Premultiplied);
    }

    void backgroundPaddingEnlargesImage() {
        TextStyle plain;
        plain.text = QStringLiteral("Hello");
        TextStyle padded = plain;
        padded.backgroundEnabled = true;
        padded.backgroundPaddingX = 20.0F;
        padded.backgroundPaddingY = 10.0F;

        const QImage base = rasterizeText(plain);
        const QImage withBackground = rasterizeText(padded);
        QCOMPARE(withBackground.width(), base.width() + 40);
        QCOMPARE(withBackground.height(), base.height() + 20);
    }

    void multilineIncreasesHeight() {
        TextStyle single;
        single.text = QStringLiteral("A");
        TextStyle twoLines = single;
        twoLines.text = QStringLiteral("A\nA");
        QVERIFY(rasterizeText(twoLines).height() > rasterizeText(single).height());
    }

    void outlineEnlargesImage() {
        TextStyle plain;
        plain.text = QStringLiteral("A");
        TextStyle outlined = plain;
        outlined.outlineEnabled = true;
        outlined.outlineWidth = 6.0F;
        QVERIFY(rasterizeText(outlined).width() > rasterizeText(plain).width());
    }
};

QTEST_MAIN(TestTextRasterizer)
#include "test_text_rasterizer.moc"
