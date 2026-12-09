#pragma once
#include "text_style.hpp"
#include <QList>
#include <QString>
#include <QVariantList>
#include <QVariantMap>
#include <vector>

namespace zexium::UI {

class EffectModel;

enum class ClipKind : int { Other, Image, Video, Text };

struct TransformParams {
    float x = 0.0F;
    float y = 0.0F;
    float z = 0.0F;
    float rotationX = 0.0F;
    float rotationY = 0.0F;
    float rotationZ = 0.0F;
    float scale = 100.0F;
    float aspect = 0.0F;
    float opacity = 1.0F;
    float cx = 0.0F;
    float cy = 0.0F;
    float cz = 0.0F;
    int blendMode = 0;
    bool backfaceVisible = true;

    auto operator==(const TransformParams &) const -> bool = default;
};

struct ClipSnapshot {
    int id = 0;
    int layer = 0;
    int startFrame = 0;
    int durationFrames = 0;
    QString type;
    ClipKind kind = ClipKind::Other;
    bool clipByUpperObject = false;
    TransformParams transform;
    TextStyle text;

    auto operator==(const ClipSnapshot &) const -> bool = default;
};

struct GroupSnapshot {
    int layer = 0;
    int layerCount = 1;
    TransformParams transform;

    auto operator==(const GroupSnapshot &) const -> bool = default;
};

struct CompositeSnapshot {
    int width = 0;
    int height = 0;
    int frame = 0;
    std::vector<ClipSnapshot> clips;
    std::vector<GroupSnapshot> groups;

    auto operator==(const CompositeSnapshot &) const -> bool = default;
};

struct SnapshotSource {
    const QVariantList &clips;
    const QVariantMap &layerStates;
    int sceneId;
    int width;
    int height;
    int frame;
    double fps;
};

[[nodiscard]] auto effectModelsOf(const QVariantMap &clip) -> QList<EffectModel *>;
[[nodiscard]] auto clipKindOf(const QString &type) -> ClipKind;
/// ブレンドモード名（日本語）を blend_layer.frag の 0..15 に変換する。未知の名前は 0（通常）。
[[nodiscard]] auto blendModeIndex(const QString &name) -> int;
[[nodiscard]] auto buildCompositeSnapshot(const SnapshotSource &source) -> CompositeSnapshot;

} // namespace zexium::UI
