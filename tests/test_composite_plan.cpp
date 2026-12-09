#include "composite_plan.hpp"
#include <QTest>
#include <cmath>

using namespace zexium::UI;

namespace {

constexpr float kTolerance = 1.0e-4F;
constexpr int kWidth = 1920;
constexpr int kHeight = 1080;

auto clip(int id, int layer, ClipKind kind = ClipKind::Image) -> ClipSnapshot { return {.id = id, .layer = layer, .kind = kind}; }

auto snapshotOf(std::vector<ClipSnapshot> clips, std::vector<GroupSnapshot> groups = {}) -> CompositeSnapshot { return {.width = kWidth, .height = kHeight, .clips = std::move(clips), .groups = std::move(groups)}; }

const TextureSizeLookup kSquare = [](int /*clipId*/) -> QSize { return {100, 100}; };

auto mapsTo(const std::optional<QPointF> &point, double u, double v) -> bool { return point && std::abs(point->x() - u) < kTolerance && std::abs(point->y() - v) < kTolerance; }

} // namespace

class TestCompositePlan : public QObject {
    Q_OBJECT

  private slots:
    void identityMapsScreenCenterToTextureCenter() {
        const auto items = buildDrawList(snapshotOf({clip(1, 0)}), kSquare);
        QCOMPARE(items.size(), 1U);
        QVERIFY(mapsTo(mapPoint(items[0].screenToTexture, {0.5, 0.5}), 0.5, 0.5));
    }

    void identityKeepsOnePixelPerUnit() {
        const auto items = buildDrawList(snapshotOf({clip(1, 0)}), kSquare);
        // 画面中心から +50px（クリップ右端）はテクスチャ u=1。
        QVERIFY(mapsTo(mapPoint(items[0].screenToTexture, {0.5 + (50.0 / kWidth), 0.5}), 1.0, 0.5));
        // 画面中心から -50px（クリップ上端、y は上が正）はテクスチャ v=0。
        QVERIFY(mapsTo(mapPoint(items[0].screenToTexture, {0.5, 0.5 - (50.0 / kHeight)}), 0.5, 0.0));
    }

    void translationMovesClip() {
        ClipSnapshot moved = clip(1, 0);
        moved.transform.x = 100.0F;
        moved.transform.y = 40.0F;
        const auto items = buildDrawList(snapshotOf({moved}), kSquare);
        QVERIFY(mapsTo(mapPoint(items[0].screenToTexture, {0.5 + (100.0 / kWidth), 0.5 - (40.0 / kHeight)}), 0.5, 0.5));
    }

    void scaleEnlargesClip() {
        ClipSnapshot scaled = clip(1, 0);
        scaled.transform.scale = 200.0F;
        const auto items = buildDrawList(snapshotOf({scaled}), kSquare);
        QVERIFY(mapsTo(mapPoint(items[0].screenToTexture, {0.5 + (100.0 / kWidth), 0.5}), 1.0, 0.5));
    }

    void skipsOtherKindAndMissingTexture() {
        const auto none = [](int /*clipId*/) -> QSize { return {}; };
        QVERIFY(buildDrawList(snapshotOf({clip(1, 0)}), none).empty());
        QVERIFY(buildDrawList(snapshotOf({clip(1, 0, ClipKind::Other)}), kSquare).empty());
    }

    void ordersByLayerAscendingKeepingInsertionOrderWithinLayer() {
        const auto items = buildDrawList(snapshotOf({clip(1, 5), clip(2, 1), clip(3, 5)}), kSquare);
        QCOMPARE(items.size(), 3U);
        QCOMPARE(items[0].clipId, 2);
        QCOMPARE(items[1].clipId, 1);
        QCOMPARE(items[2].clipId, 3);
    }

    void backfaceCulledOnlyWhenHidden() {
        ClipSnapshot flipped = clip(1, 0);
        flipped.transform.rotationY = 180.0F;
        flipped.transform.backfaceVisible = false;
        QVERIFY(buildDrawList(snapshotOf({flipped}), kSquare).empty());
        flipped.transform.backfaceVisible = true;
        QCOMPARE(buildDrawList(snapshotOf({flipped}), kSquare).size(), 1U);
    }

    void behindCameraIsSkipped() {
        ClipSnapshot behind = clip(1, 0);
        behind.transform.z = 5000.0F;
        QVERIFY(buildDrawList(snapshotOf({behind}), kSquare).empty());
    }

    void zeroScaleIsSkipped() {
        ClipSnapshot flat = clip(1, 0);
        flat.transform.scale = 0.0F;
        QVERIFY(buildDrawList(snapshotOf({flat}), kSquare).empty());
    }

    void groupCoversLayersAboveItsOwn() {
        const GroupSnapshot group{.layer = 2, .layerCount = 3};
        QVERIFY(!groupCovers(group, 2));
        QVERIFY(groupCovers(group, 3));
        QVERIFY(groupCovers(group, 5));
        QVERIFY(!groupCovers(group, 6));
    }

    void groupTransformAndOpacityApplyToCoveredClips() {
        GroupSnapshot group{.layer = 0, .layerCount = 1};
        group.transform.x = 200.0F;
        group.transform.opacity = 0.5F;
        ClipSnapshot covered = clip(1, 1);
        covered.transform.opacity = 0.5F;
        const auto items = buildDrawList(snapshotOf({covered, clip(2, 2)}, {group}), kSquare);
        QCOMPARE(items.size(), 2U);
        QVERIFY(mapsTo(mapPoint(items[0].screenToTexture, {0.5 + (200.0 / kWidth), 0.5}), 0.5, 0.5));
        QVERIFY(std::abs(items[0].opacity - 0.25F) < kTolerance);
        QVERIFY(mapsTo(mapPoint(items[1].screenToTexture, {0.5, 0.5}), 0.5, 0.5));
        QVERIFY(std::abs(items[1].opacity - 1.0F) < kTolerance);
    }

    void maskReferencesNearestLowerLayer() {
        ClipSnapshot clipped = clip(3, 4);
        clipped.clipByUpperObject = true;
        ClipSnapshot lonely = clip(4, 0);
        lonely.clipByUpperObject = true;
        const auto items = buildDrawList(snapshotOf({clip(1, 1), clip(2, 2), clipped, lonely}), kSquare);
        QCOMPARE(items.size(), 4U);
        QCOMPARE(items[0].clipId, 4);
        QCOMPARE(items[0].maskIndex, -1);
        QCOMPARE(items[3].clipId, 3);
        QCOMPARE(items[3].maskIndex, 2);
        QCOMPARE(items[2].clipId, 2);
    }

    void blendModeAndOpacityAreCarried() {
        ClipSnapshot blended = clip(1, 0);
        blended.transform.blendMode = 2;
        blended.transform.opacity = 2.0F;
        const auto items = buildDrawList(snapshotOf({blended}), kSquare);
        QCOMPARE(items[0].blendMode, 2);
        QCOMPARE(items[0].opacity, 1.0F);
    }

    void emptyProjectYieldsNothing() { QVERIFY(buildDrawList({}, kSquare).empty()); }
};

QTEST_MAIN(TestCompositePlan)
#include "test_composite_plan.moc"
