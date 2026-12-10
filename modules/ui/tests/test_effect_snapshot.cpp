#include <QTest>
#include <algorithm>
#include <cmath>
#include <zexium/ui/composite_plan.hpp>
#include <zexium/ui/composite_snapshot.hpp>
#include <zexium/ui/legacy/effect_model.hpp>

using namespace zexium::UI;
using namespace Qt::StringLiterals;

namespace {

constexpr float kTolerance = 1.0e-4F;

auto makeEffect(const QString &id, const QVariantMap &params) -> std::unique_ptr<EffectModel> { return std::make_unique<EffectModel>(id, id, u"effect"_s, QStringList{}, params); }

auto uniformOf(const EffectSnapshot &effect, const QString &name) -> float {
    const auto it = std::ranges::find(effect.uniforms, name, &UniformValue::name);
    return it != effect.uniforms.cend() ? it->value[0] : std::nanf("");
}

auto makeClip(int id, const QList<QObject *> &effects) -> QVariantMap {
    return {
        {u"id"_s, id}, {u"sceneId"_s, 0}, {u"type"_s, u"image"_s}, {u"layer"_s, 0}, {u"startFrame"_s, 0}, {u"durationFrames"_s, 10}, {u"clipByUpperObject"_s, false}, {u"effectModels"_s, QVariant::fromValue(effects)},
    };
}

const QVariantMap kNoLayerStates;

auto sourceOf(const QVariantList &clips) -> SnapshotSource { return {.clips = clips, .layerStates = kNoLayerStates, .sceneId = 0, .width = 1920, .height = 1080, .frame = 0, .fps = 60.0}; }

} // namespace

class TestEffectSnapshot : public QObject {
    Q_OBJECT

  private slots:
    void nonFilterEffectsAreNotResolved() {
        const auto transform = makeEffect(u"transform"_s, {});
        QVERIFY(!resolveEffect(*transform, 0, 60.0).has_value());
    }

    void mosaicClampsSizeToOne() {
        const auto mosaic = makeEffect(u"mosaic"_s, {{u"size"_s, 0.5}});
        const auto resolved = resolveEffect(*mosaic, 0, 60.0);
        QVERIFY(resolved.has_value());
        QCOMPARE(resolved->kind, EffectKind::Mosaic);
        QVERIFY(std::abs(uniformOf(*resolved, u"size"_s) - 1.0F) < kTolerance);
    }

    void clippingCenterProducesOffset() {
        const auto clipping = makeEffect(u"clipping"_s, {{u"top"_s, 10}, {u"bottom"_s, 30}, {u"left"_s, 4}, {u"right"_s, 20}, {u"center"_s, true}});
        const auto resolved = resolveEffect(*clipping, 0, 60.0);
        QVERIFY(resolved.has_value());
        QVERIFY(std::abs(resolved->offsetX - 8.0F) < kTolerance);
        QVERIFY(std::abs(resolved->offsetY - 10.0F) < kTolerance);
    }

    void vibrationTimeUsesRelativeFrame() {
        const auto vibration = makeEffect(u"vibration"_s, {{u"speed"_s, 20}, {u"seed"_s, 3}});
        const auto resolved = resolveEffect(*vibration, 5, 60.0);
        QVERIFY(resolved.has_value());
        QVERIFY(std::abs(uniformOf(*resolved, u"time"_s) - 13.0F) < kTolerance);
    }

    void snapshotKeepsChainOrderAndSkipsDisabled() {
        const auto blur = makeEffect(u"lens_blur"_s, {});
        const auto mosaic = makeEffect(u"mosaic"_s, {});
        const auto clipping = makeEffect(u"clipping"_s, {{u"center"_s, true}, {u"right"_s, 10}});
        mosaic->setEnabled(false);
        const QVariantList clips{makeClip(1, {blur.get(), mosaic.get(), clipping.get()})};

        const CompositeSnapshot snapshot = buildCompositeSnapshot(sourceOf(clips));
        QCOMPARE(snapshot.clips.size(), 1U);
        const ClipSnapshot &clip = snapshot.clips.front();
        QCOMPARE(clip.effects.size(), 2U);
        QCOMPARE(clip.effects[0].kind, EffectKind::LensBlur);
        QCOMPARE(clip.effects[1].kind, EffectKind::Clipping);
        QVERIFY(std::abs(clip.offsetX - 5.0F) < kTolerance);
    }

    void contentOffsetShiftsTextureMapping() {
        ClipSnapshot clip{.id = 1, .kind = ClipKind::Image};
        clip.offsetX = 50.0F;
        clip.offsetY = 20.0F;
        const CompositeSnapshot snapshot{.width = 1920, .height = 1080, .clips = {clip}};
        const auto items = buildDrawList(snapshot, [](int) -> QSize { return {100, 100}; });
        QCOMPARE(items.size(), 1U);
        const auto mapped = mapPoint(items[0].screenToTexture, {0.5, 0.5});
        QVERIFY(mapped.has_value());
        QVERIFY(std::abs(mapped->x() - 0.0) < kTolerance);
        QVERIFY(std::abs(mapped->y() - 0.3) < kTolerance);
    }
};

QTEST_MAIN(TestEffectSnapshot)
#include "test_effect_snapshot.moc"
