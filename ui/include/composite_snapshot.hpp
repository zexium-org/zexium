#pragma once
#include <QList>
#include <QString>
#include <QVariantList>
#include <QVariantMap>
#include <vector>

namespace AviQtl::UI {

class EffectModel;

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

    auto operator==(const TransformParams &) const -> bool = default;
};

struct ClipSnapshot {
    int id = 0;
    int layer = 0;
    int startFrame = 0;
    int durationFrames = 0;
    QString type;
    bool clipByUpperObject = false;
    TransformParams transform;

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
[[nodiscard]] auto buildCompositeSnapshot(const SnapshotSource &source) -> CompositeSnapshot;

} // namespace AviQtl::UI
