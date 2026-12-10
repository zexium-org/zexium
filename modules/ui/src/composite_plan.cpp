#include <zexium/ui/composite_plan.hpp>
#include <QMatrix4x4>
#include <QVector4D>
#include <algorithm>
#include <cmath>

namespace zexium::UI {

namespace {

using Mat3 = std::array<double, 9>;

constexpr float kFieldOfViewDegrees = 60.0F;
constexpr float kNearPlane = 1.0F;
constexpr float kFarPlaneScale = 1000.0F;
constexpr float kPercent = 100.0F;
constexpr double kMinDeterminant = 1.0e-12;

constexpr Mat3 kNdcFromScreen{2.0, 0.0, -1.0, 0.0, -2.0, 1.0, 0.0, 0.0, 1.0};

auto multiply(const Mat3 &a, const Mat3 &b) -> Mat3 {
    Mat3 result{};
    for (int row = 0; row < 3; ++row) {
        for (int col = 0; col < 3; ++col) {
            double sum = 0.0;
            for (int k = 0; k < 3; ++k) {
                sum += a[(row * 3) + k] * b[(k * 3) + col];
            }
            result[(row * 3) + col] = sum;
        }
    }
    return result;
}

auto determinant(const Mat3 &m) -> double { return (m[0] * ((m[4] * m[8]) - (m[5] * m[7]))) - (m[1] * ((m[3] * m[8]) - (m[5] * m[6]))) + (m[2] * ((m[3] * m[7]) - (m[4] * m[6]))); }

/// 前提: det == determinant(m) かつ |det| >= kMinDeterminant。
auto inverse(const Mat3 &m, double det) -> Mat3 {
    const double inv = 1.0 / det;
    return {
        ((m[4] * m[8]) - (m[5] * m[7])) * inv, ((m[2] * m[7]) - (m[1] * m[8])) * inv, ((m[1] * m[5]) - (m[2] * m[4])) * inv, ((m[5] * m[6]) - (m[3] * m[8])) * inv, ((m[0] * m[8]) - (m[2] * m[6])) * inv,
        ((m[2] * m[3]) - (m[0] * m[5])) * inv, ((m[3] * m[7]) - (m[4] * m[6])) * inv, ((m[1] * m[6]) - (m[0] * m[7])) * inv, ((m[0] * m[4]) - (m[1] * m[3])) * inv,
    };
}

/// カメラ: z=0 平面が 1 ワールド単位 = 1 ピクセルになる距離に置き、原点を向く。
auto makeViewProjection(int width, int height) -> QMatrix4x4 {
    const float halfHeight = static_cast<float>(height) / 2.0F;
    const float distance = halfHeight / std::tan(qDegreesToRadians(kFieldOfViewDegrees / 2.0F));
    QMatrix4x4 projection;
    projection.perspective(kFieldOfViewDegrees, static_cast<float>(width) / static_cast<float>(height), kNearPlane, distance * kFarPlaneScale);
    QMatrix4x4 view;
    view.translate(0.0F, 0.0F, -distance);
    return projection * view;
}

/// M = T(position) · T(pivot) · Rz·Ry·Rx · S · T(-pivot)。ピボットは回転・拡縮で不動（旧 transform.frag と同一）。
/// 縦横比: aspect/100 を [-1, 1] に丸め、正で横幅、負で縦幅を縮小する。
auto modelMatrix(const TransformParams &t) -> QMatrix4x4 {
    const float base = std::max(0.0F, t.scale) / kPercent;
    const float aspect = std::clamp(t.aspect / kPercent, -1.0F, 1.0F);
    QMatrix4x4 m;
    m.translate(t.x, t.y, t.z);
    m.translate(t.cx, t.cy, t.cz);
    m.rotate(-t.rotationZ, 0.0F, 0.0F, 1.0F);
    m.rotate(t.rotationY, 0.0F, 1.0F, 0.0F);
    m.rotate(t.rotationX, 1.0F, 0.0F, 0.0F);
    m.scale(base * (1.0F - std::max(0.0F, aspect)), base * (1.0F + std::min(0.0F, aspect)), 1.0F);
    m.translate(-t.cx, -t.cy, -t.cz);
    return m;
}

struct Placement {
    QMatrix4x4 matrix;
    float opacity = 1.0F;
};

auto groupPlacement(const CompositeSnapshot &snapshot, int layer) -> Placement {
    Placement placement;
    for (const GroupSnapshot &group : snapshot.groups) {
        if (groupCovers(group, layer)) {
            placement.matrix *= modelMatrix(group.transform);
            placement.opacity *= group.transform.opacity;
        }
    }
    return placement;
}

auto placeClip(const ClipSnapshot &clip, QSize texture, const QMatrix4x4 &viewProjection, const Placement &group) -> std::optional<DrawItem> {
    QMatrix4x4 contentShift;
    contentShift.translate(clip.offsetX, -clip.offsetY, 0.0F);
    const QMatrix4x4 mvp = viewProjection * group.matrix * modelMatrix(clip.transform) * contentShift;
    const auto halfWidth = static_cast<float>(texture.width()) / 2.0F;
    const auto halfHeight = static_cast<float>(texture.height()) / 2.0F;
    const std::array corners{QVector4D(-halfWidth, -halfHeight, 0.0F, 1.0F), QVector4D(halfWidth, -halfHeight, 0.0F, 1.0F), QVector4D(halfWidth, halfHeight, 0.0F, 1.0F), QVector4D(-halfWidth, halfHeight, 0.0F, 1.0F)};
    if (std::ranges::all_of(corners, [&mvp](const QVector4D &corner) -> bool { return (mvp * corner).w() <= 0.0F; })) {
        return std::nullopt;
    }

    const Mat3 clipFromLocal{mvp(0, 0), mvp(0, 1), mvp(0, 3), mvp(1, 0), mvp(1, 1), mvp(1, 3), mvp(3, 0), mvp(3, 1), mvp(3, 3)};
    const double det = determinant(clipFromLocal);
    if (std::abs(det) < kMinDeterminant || (!clip.transform.backfaceVisible && det < 0.0)) {
        return std::nullopt;
    }
    const Mat3 textureFromLocal{1.0 / texture.width(), 0.0, 0.5, 0.0, -1.0 / texture.height(), 0.5, 0.0, 0.0, 1.0};
    const Mat3 total = multiply(textureFromLocal, multiply(inverse(clipFromLocal, det), kNdcFromScreen));

    DrawItem item{
        .clipId = clip.id,
        .layer = clip.layer,
        .opacity = std::clamp(clip.transform.opacity * group.opacity, 0.0F, 1.0F),
        .blendMode = clip.transform.blendMode,
        .effects = clip.effects,
    };
    std::ranges::transform(total, item.screenToTexture.begin(), [](double v) -> float { return static_cast<float>(v); });
    return item;
}

auto nearestLowerLayer(const std::vector<DrawItem> &items, int layer) -> int {
    for (auto i = static_cast<int>(items.size()) - 1; i >= 0; --i) {
        if (items[static_cast<size_t>(i)].layer < layer) {
            return i;
        }
    }
    return -1;
}

} // namespace

auto groupCovers(const GroupSnapshot &group, int layer) -> bool { return layer > group.layer && layer <= group.layer + group.layerCount; }

auto buildDrawList(const CompositeSnapshot &snapshot, const TextureSizeLookup &sizeOf) -> std::vector<DrawItem> {
    std::vector<DrawItem> items;
    if (snapshot.width <= 0 || snapshot.height <= 0) {
        return items;
    }
    const QMatrix4x4 viewProjection = makeViewProjection(snapshot.width, snapshot.height);

    std::vector<const ClipSnapshot *> ordered;
    for (const ClipSnapshot &clip : snapshot.clips) {
        if (clip.kind != ClipKind::Other) {
            ordered.push_back(&clip);
        }
    }
    std::ranges::stable_sort(ordered, {}, [](const ClipSnapshot *clip) -> int { return clip->layer; });

    for (const ClipSnapshot *clip : ordered) {
        const QSize texture = sizeOf(clip->id);
        if (texture.isEmpty()) {
            continue;
        }
        std::optional<DrawItem> item = placeClip(*clip, texture, viewProjection, groupPlacement(snapshot, clip->layer));
        if (!item) {
            continue;
        }
        if (clip->clipByUpperObject) {
            item->maskIndex = nearestLowerLayer(items, clip->layer);
        }
        items.push_back(*item);
    }
    return items;
}

auto mapPoint(const Homography &h, QPointF screenUv) -> std::optional<QPointF> {
    const double x = screenUv.x();
    const double y = screenUv.y();
    const double w = (h[6] * x) + (h[7] * y) + h[8];
    if (w <= 0.0) {
        return std::nullopt;
    }
    return QPointF(((h[0] * x) + (h[1] * y) + h[2]) / w, ((h[3] * x) + (h[4] * y) + h[5]) / w);
}

} // namespace zexium::UI
