#include <QTest>
#include <zexium/ui/composite_snapshot.hpp>
#include <zexium/ui/legacy/effect_model.hpp>

using namespace zexium::UI;

namespace {

auto makeClip(int id, int layer, int start, int duration, int sceneId, const QList<QObject *> &effects, const QString &type = QStringLiteral("rect")) -> QVariantMap {
    return {
        {QStringLiteral("id"), id},
        {QStringLiteral("sceneId"), sceneId},
        {QStringLiteral("type"), type},
        {QStringLiteral("layer"), layer},
        {QStringLiteral("startFrame"), start},
        {QStringLiteral("durationFrames"), duration},
        {QStringLiteral("clipByUpperObject"), false},
        {QStringLiteral("effectModels"), QVariant::fromValue(effects)},
    };
}

auto makeSource(const QVariantList &clips, const QVariantMap &layerStates, int sceneId, int frame) -> SnapshotSource { return {.clips = clips, .layerStates = layerStates, .sceneId = sceneId, .width = 1920, .height = 1080, .frame = frame, .fps = 60.0}; }

} // namespace

class TestCompositeSnapshot : public QObject {
    Q_OBJECT

  private slots:
    void includesOnlyClipsActiveAtFrame() {
        EffectModel transform(QStringLiteral("transform"), QStringLiteral("T"), QStringLiteral("effect"), {}, {{"x", 10}});
        const QVariantList clips{makeClip(1, 0, 0, 10, 0, {&transform}), makeClip(2, 1, 10, 10, 0, {&transform})};
        const QVariantMap states;

        const CompositeSnapshot at5 = buildCompositeSnapshot(makeSource(clips, states, 0, 5));
        QCOMPARE(at5.clips.size(), 1U);
        QCOMPARE(at5.clips.front().id, 1);

        const CompositeSnapshot at10 = buildCompositeSnapshot(makeSource(clips, states, 0, 10));
        QCOMPARE(at10.clips.size(), 1U);
        QCOMPARE(at10.clips.front().id, 2);
    }

    void excludesHiddenLayerAndForeignScene() {
        const QVariantList clips{makeClip(1, 3, 0, 10, 0, {}), makeClip(2, 4, 0, 10, 7, {})};
        const QVariantMap states{{QStringLiteral("3"), QVariantMap{{QStringLiteral("visible"), false}}}};

        QVERIFY(buildCompositeSnapshot(makeSource(clips, states, 0, 0)).clips.empty());
    }

    void readsTransformParams() {
        EffectModel transform(QStringLiteral("transform"), QStringLiteral("T"), QStringLiteral("effect"), {}, {{"x", 12.5}, {"scale", 50}, {"opacity", 0.5}});
        const QVariantList clips{makeClip(1, 0, 0, 10, 0, {&transform})};

        const CompositeSnapshot snapshot = buildCompositeSnapshot(makeSource(clips, {}, 0, 0));
        const TransformParams &params = snapshot.clips.front().transform;
        QCOMPARE(params.x, 12.5F);
        QCOMPARE(params.scale, 50.0F);
        QCOMPARE(params.opacity, 0.5F);
        QCOMPARE(params.aspect, 0.0F);
    }

    void evaluatesKeyframesRelativeToClipStart() {
        EffectModel transform(QStringLiteral("transform"), QStringLiteral("T"), QStringLiteral("effect"), {}, {{"x", 0}});
        transform.setKeyframe(QStringLiteral("x"), 0, QVariant(0), {{"interp", QStringLiteral("linear")}});
        transform.setKeyframe(QStringLiteral("x"), 10, QVariant(100), {{"interp", QStringLiteral("none")}});
        const QVariantList clips{makeClip(1, 0, 20, 11, 0, {&transform})};

        const CompositeSnapshot snapshot = buildCompositeSnapshot(makeSource(clips, {}, 0, 25));
        QCOMPARE(snapshot.clips.front().transform.x, 50.0F);
    }

    void extractsGroupsSortedByLayer() {
        EffectModel upper(QStringLiteral("GroupControl"), QStringLiteral("G"), QStringLiteral("object"), {}, {{"layerCount", 3}, {"x", 5}});
        EffectModel lower(QStringLiteral("GroupControl"), QStringLiteral("G"), QStringLiteral("object"), {}, {{"layerCount", 0}});
        const QVariantList clips{makeClip(1, 8, 0, 10, 0, {&upper}), makeClip(2, 2, 0, 10, 0, {&lower})};

        const CompositeSnapshot snapshot = buildCompositeSnapshot(makeSource(clips, {}, 0, 0));
        QVERIFY(snapshot.clips.empty());
        QCOMPARE(snapshot.groups.size(), 2U);
        QCOMPARE(snapshot.groups[0].layer, 2);
        QCOMPARE(snapshot.groups[0].layerCount, 1);
        QCOMPARE(snapshot.groups[1].layer, 8);
        QCOMPARE(snapshot.groups[1].layerCount, 3);
        QCOMPARE(snapshot.groups[1].transform.x, 5.0F);
    }

    void classifiesClipKindFromType() {
        QCOMPARE(clipKindOf(QStringLiteral("image")), ClipKind::Image);
        QCOMPARE(clipKindOf(QStringLiteral("video")), ClipKind::Video);
        QCOMPARE(clipKindOf(QStringLiteral("text")), ClipKind::Text);
        QCOMPARE(clipKindOf(QStringLiteral("rect")), ClipKind::Other);
    }

    void mapsBlendModeNames() {
        QCOMPARE(blendModeIndex(QStringLiteral("通常")), 0);
        QCOMPARE(blendModeIndex(QStringLiteral("乗算")), 2);
        QCOMPARE(blendModeIndex(QStringLiteral("輝度")), 15);
        QCOMPARE(blendModeIndex(QStringLiteral("未知")), 0);
    }

    void readsPivotBlendAndBackfaceFromTransform() {
        EffectModel transform(QStringLiteral("transform"), QStringLiteral("T"), QStringLiteral("effect"), {}, {{"cx", 3}, {"cy", 4}, {"cz", 5}, {"blendMode", QStringLiteral("スクリーン")}, {"backfaceVisible", false}});
        const QVariantList clips{makeClip(1, 0, 0, 10, 0, {&transform}, QStringLiteral("image"))};

        const CompositeSnapshot composite = buildCompositeSnapshot(makeSource(clips, {}, 0, 0));
        const ClipSnapshot &snapshot = composite.clips.front();
        QCOMPARE(snapshot.kind, ClipKind::Image);
        QCOMPARE(snapshot.transform.cx, 3.0F);
        QCOMPARE(snapshot.transform.cz, 5.0F);
        QCOMPARE(snapshot.transform.blendMode, 1);
        QVERIFY(!snapshot.transform.backfaceVisible);
    }

    void readsTextStyleOnlyForTextClips() {
        EffectModel text(QStringLiteral("text"), QStringLiteral("T"), QStringLiteral("object"), {},
                         {{"text", QStringLiteral("abc")}, {"fontSize", 32}, {"fontBold", true}, {"outlineEnabled", true}, {"color", QStringLiteral("#ff0000")}, {"bgEnabled", true}});
        const QVariantList textClips{makeClip(1, 0, 0, 10, 0, {&text}, QStringLiteral("text"))};
        const TextStyle &style = buildCompositeSnapshot(makeSource(textClips, {}, 0, 0)).clips.front().text;
        QCOMPARE(style.text, QStringLiteral("abc"));
        QCOMPARE(style.fontSize, 32.0F);
        QVERIFY(style.bold);
        QVERIFY(style.outlineEnabled);
        QVERIFY(style.backgroundEnabled);
        QCOMPARE(style.color, QColor(255, 0, 0));

        const QVariantList imageClips{makeClip(2, 0, 0, 10, 0, {&text}, QStringLiteral("image"))};
        QCOMPARE(buildCompositeSnapshot(makeSource(imageClips, {}, 0, 0)).clips.front().text, TextStyle{});
    }

    void effectModelsOfIgnoresInvalidEntries() {
        QCOMPARE(effectModelsOf({}).size(), 0);
        QCOMPARE(effectModelsOf({{QStringLiteral("effectModels"), 42}}).size(), 0);
    }
};

QTEST_MAIN(TestCompositeSnapshot)
#include "test_composite_snapshot.moc"
