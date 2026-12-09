#include "composite_snapshot.hpp"
#include "effect_model.hpp"
#include <QSequentialIterable>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace AviQtl::UI {

namespace {

constexpr QLatin1StringView kTransformEffectId{"transform"};
constexpr QLatin1StringView kGroupEffectId{"GroupControl"};

auto findEffect(const QList<EffectModel *> &models, QLatin1StringView id) -> const EffectModel * {
    const auto it = std::ranges::find_if(models, [id](const EffectModel *model) -> bool { return model != nullptr && model->id() == id; });
    return it != models.cend() ? *it : nullptr;
}

auto readParam(const EffectModel &model, QLatin1StringView key, int relFrame, double fps, float fallback) -> float {
    const QString name{key};
    QVariant value = model.evaluatedParam(name, relFrame, fps);
    if (!value.isValid() || value.isNull()) {
        value = model.params().value(name);
    }
    bool ok = false;
    const double number = value.toDouble(&ok);
    return ok ? static_cast<float>(number) : fallback;
}

auto readTransform(const EffectModel &model, int relFrame, double fps) -> TransformParams {
    const auto read = [&](QLatin1StringView key, float fallback) -> float { return readParam(model, key, relFrame, fps, fallback); };
    return {
        .x = read("x"_L1, 0.0F),
        .y = read("y"_L1, 0.0F),
        .z = read("z"_L1, 0.0F),
        .rotationX = read("rotationX"_L1, 0.0F),
        .rotationY = read("rotationY"_L1, 0.0F),
        .rotationZ = read("rotationZ"_L1, 0.0F),
        .scale = read("scale"_L1, 100.0F),
        .aspect = read("aspect"_L1, 0.0F),
        .opacity = read("opacity"_L1, 1.0F),
    };
}

auto isLayerVisible(const QVariantMap &layerStates, int layer) -> bool {
    const QVariant state = layerStates.value(QString::number(layer));
    return !state.isValid() || state.toMap().value(QStringLiteral("visible"), true).toBool();
}

auto isClipVisible(const SnapshotSource &source, const QVariantMap &clip) -> bool {
    const int clipScene = clip.value(QStringLiteral("sceneId"), -1).toInt();
    if (source.sceneId != -1 && clipScene != -1 && clipScene != source.sceneId) {
        return false;
    }
    const int start = clip.value(QStringLiteral("startFrame")).toInt();
    const int duration = clip.value(QStringLiteral("durationFrames")).toInt();
    return source.frame >= start && source.frame < start + duration && isLayerVisible(source.layerStates, clip.value(QStringLiteral("layer")).toInt());
}

} // namespace

auto effectModelsOf(const QVariantMap &clip) -> QList<EffectModel *> {
    QList<EffectModel *> models;
    const QVariant raw = clip.value(QStringLiteral("effectModels"));
    if (!raw.canConvert<QSequentialIterable>()) {
        return models;
    }
    for (const QVariant &entry : raw.value<QSequentialIterable>()) {
        if (auto *model = qobject_cast<EffectModel *>(entry.value<QObject *>())) {
            models.append(model);
        }
    }
    return models;
}

auto buildCompositeSnapshot(const SnapshotSource &source) -> CompositeSnapshot {
    CompositeSnapshot snapshot{.width = source.width, .height = source.height, .frame = source.frame};

    for (const QVariant &entry : source.clips) {
        const QVariantMap clip = entry.toMap();
        const QList<EffectModel *> models = effectModelsOf(clip);
        const int layer = clip.value(QStringLiteral("layer")).toInt();
        const int relFrame = source.frame - clip.value(QStringLiteral("startFrame")).toInt();

        if (const EffectModel *group = findEffect(models, kGroupEffectId)) {
            const int layerCount = std::max(1, static_cast<int>(readParam(*group, "layerCount"_L1, relFrame, source.fps, 1.0F)));
            snapshot.groups.push_back({.layer = layer, .layerCount = layerCount, .transform = readTransform(*group, relFrame, source.fps)});
            continue;
        }
        if (!isClipVisible(source, clip)) {
            continue;
        }
        const EffectModel *transform = findEffect(models, kTransformEffectId);
        snapshot.clips.push_back({
            .id = clip.value(QStringLiteral("id")).toInt(),
            .layer = layer,
            .startFrame = clip.value(QStringLiteral("startFrame")).toInt(),
            .durationFrames = clip.value(QStringLiteral("durationFrames")).toInt(),
            .type = clip.value(QStringLiteral("type")).toString(),
            .clipByUpperObject = clip.value(QStringLiteral("clipByUpperObject")).toBool(),
            .transform = transform != nullptr ? readTransform(*transform, relFrame, source.fps) : TransformParams{},
        });
    }

    std::ranges::sort(snapshot.groups, {}, &GroupSnapshot::layer);
    return snapshot;
}

} // namespace AviQtl::UI
