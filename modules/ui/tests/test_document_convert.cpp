#include <QTest>
#include <zexium/ui/legacy/document_convert.hpp>
#include <zexium/ui/legacy/effect_model.hpp>

using namespace zexium;

class TestDocumentConvert : public QObject {
    Q_OBJECT

  private slots:
    void paramValueMapsScalarTypes() {
        QCOMPARE(std::get<bool>(UI::toParamValue(true)), true);
        QCOMPARE(std::get<std::int64_t>(UI::toParamValue(7)), std::int64_t{7});
        QCOMPARE(std::get<std::int64_t>(UI::toParamValue(qlonglong{1} << 40)), std::int64_t{1} << 40);
        QCOMPARE(std::get<double>(UI::toParamValue(1.5)), 1.5);
        QCOMPARE(std::get<std::string>(UI::toParamValue(QStringLiteral("abc"))), std::string("abc"));
    }

    void paramValueDropsUnsupportedTypes() {
        QVERIFY(std::holds_alternative<std::monostate>(UI::toParamValue(QVariant())));
        QVERIFY(std::holds_alternative<std::monostate>(UI::toParamValue(QVariantList{1, 2})));
        QVERIFY(std::holds_alternative<std::monostate>(UI::toParamValue(QVariantMap{{"k", 1}})));
    }

    void clipFieldsAreConverted() {
        UI::ClipData clip;
        clip.id = 5;
        clip.sceneId = 2;
        clip.type = QStringLiteral("rect");
        clip.startFrame = 10;
        clip.durationFrames = 30;
        clip.layer = 3;
        clip.clipByUpperObject = true;
        clip.params = {{"w", 100}};
        clip.audioPlugins.push_back({QStringLiteral("eq"), false, {{"gain", 0.5}}});

        const Core::Clip out = UI::toCoreClip(clip);
        QCOMPARE(out.id, Core::ClipId{5});
        QCOMPARE(out.sceneId, Core::SceneId{2});
        QCOMPARE(out.type, std::string("rect"));
        QCOMPARE(out.start, Core::FrameIndex{10});
        QCOMPARE(out.end(), Core::FrameIndex{40});
        QCOMPARE(out.layer, Core::LayerIndex{3});
        QVERIFY(out.clipByUpperObject);
        QCOMPARE(std::get<std::int64_t>(out.params.at("w")), std::int64_t{100});
        QCOMPARE(out.audioPlugins.size(), std::size_t{1});
        QVERIFY(!out.audioPlugins.front().enabled);
    }

    void effectKeyframesAreConverted() {
        UI::EffectModel effect(QStringLiteral("transform"), QStringLiteral("T"), QStringLiteral("effect"), {}, {{"x", 0.0}});
        effect.setKeyframe(QStringLiteral("x"), 10, 100.0, {{"interp", QStringLiteral("ease_in_quad")}});

        UI::ClipData clip;
        clip.effects.append(&effect);
        clip.effects.append(nullptr);

        const Core::Clip out = UI::toCoreClip(clip);
        QCOMPARE(out.effects.size(), std::size_t{1});
        const Core::Track &track = out.effects.front().tracks.at("x");
        QCOMPARE(track.start.frame, Core::FrameIndex{0});
        QCOMPARE(track.points.size(), std::size_t{1});
        QCOMPARE(track.points.front().frame, Core::FrameIndex{10});
        QCOMPARE(track.points.front().interpolation, Core::Interpolation::easeInQuad);
        QCOMPARE(Core::toDouble(track.points.front().value).value_or(-1.0), 100.0);
    }

    void sceneDropsDuplicateClipIds() {
        UI::SceneData scene;
        scene.id = 1;
        scene.name = QStringLiteral("s");
        scene.lockedLayers = {1, 2};
        scene.gridMode = QStringLiteral("Manual");
        UI::ClipData a;
        a.id = 1;
        UI::ClipData b;
        b.id = 1;
        UI::ClipData c;
        c.id = 2;
        scene.clips = {a, b, c};

        const Core::Scene out = UI::toCoreScene(scene);
        QCOMPARE(out.clips.size(), std::size_t{2});
        QCOMPARE(out.lockedLayers.size(), std::size_t{2});
        QCOMPARE(out.grid.mode, std::string("Manual"));
    }
};

QTEST_MAIN(TestDocumentConvert)
#include "test_document_convert.moc"
