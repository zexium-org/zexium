#include "composite_snapshot.hpp"
#include "effect_model.hpp"
#include <QTest>

using namespace AviQtl::UI;

namespace {

auto makeClip(int id, int layer, int start, int duration, int sceneId, const QList<QObject *> &effects) -> QVariantMap {
    return {
        {QStringLiteral("id"), id},
        {QStringLiteral("sceneId"), sceneId},
        {QStringLiteral("type"), QStringLiteral("rect")},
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

    void effectModelsOfIgnoresInvalidEntries() {
        QCOMPARE(effectModelsOf({}).size(), 0);
        QCOMPARE(effectModelsOf({{QStringLiteral("effectModels"), 42}}).size(), 0);
    }
};

QTEST_MAIN(TestCompositeSnapshot)
#include "test_composite_snapshot.moc"
