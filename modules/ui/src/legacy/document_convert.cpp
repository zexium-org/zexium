#include <QDebug>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <zexium/core/interpolation.hpp>
#include <zexium/ui/legacy/document_convert.hpp>
#include <zexium/ui/legacy/effect_model.hpp>

namespace zexium::UI {

namespace {

auto toCoreKeyframe(const QVariantMap &point) -> Core::Keyframe {
    Core::Keyframe keyframe;
    keyframe.frame = Core::FrameIndex{point.value(QStringLiteral("frame")).toInt()};
    keyframe.value = toParamValue(point.value(QStringLiteral("value")));
    keyframe.interpolation = Core::parseInterpolation(point.value(QStringLiteral("interp")).toString().toStdString()).value_or(Core::Interpolation::linear);

    const QVariantMap modeParams = point.value(QStringLiteral("modeParams")).toMap();
    keyframe.shape.amplitude = modeParams.value(QStringLiteral("amplitude"), keyframe.shape.amplitude).toDouble();
    keyframe.shape.period = modeParams.value(QStringLiteral("period"), keyframe.shape.period).toDouble();
    keyframe.stepFrames = Core::FrameCount{std::max(1, modeParams.value(QStringLiteral("stepFrames"), 1).toInt())};

    const QVariantList bezier = point.value(QStringLiteral("points")).toList();
    keyframe.bezier.reserve(static_cast<std::size_t>(bezier.size()));
    for (const QVariant &value : bezier)
        keyframe.bezier.push_back(value.toDouble());
    return keyframe;
}

/// flat は [start, points...]。空の場合は定数トラック。
auto toCoreTrack(const QVariantList &flat, const QVariant &fallback) -> Core::Track {
    if (flat.isEmpty())
        return Core::Track::constant(toParamValue(fallback));
    Core::Track track;
    track.start = toCoreKeyframe(flat.front().toMap());
    track.points.reserve(static_cast<std::size_t>(flat.size() - 1));
    for (qsizetype i = 1; i < flat.size(); ++i)
        track.points.push_back(toCoreKeyframe(flat[i].toMap()));
    return track;
}

auto toCoreEffect(const EffectModel &effect) -> Core::EffectInstance {
    Core::EffectInstance instance;
    instance.effectId = effect.id().toStdString();
    instance.enabled = effect.isEnabled();
    const QVariantMap params = effect.params();
    instance.params = toParamMap(params);
    const QVariantMap tracks = effect.keyframeTracks();
    for (auto it = tracks.cbegin(); it != tracks.cend(); ++it)
        instance.tracks.emplace(it.key().toStdString(), toCoreTrack(effect.keyframeListForUi(it.key()), params.value(it.key())));
    return instance;
}

} // namespace

auto toParamValue(const QVariant &variant) -> Core::ParamValue {
    switch (variant.typeId()) {
    case QMetaType::Bool:
        return variant.toBool();
    case QMetaType::Short:
    case QMetaType::UShort:
    case QMetaType::Int:
    case QMetaType::UInt:
    case QMetaType::Long:
    case QMetaType::ULong:
    case QMetaType::LongLong:
    case QMetaType::ULongLong:
        return static_cast<std::int64_t>(variant.toLongLong());
    case QMetaType::Float:
    case QMetaType::Double:
        return variant.toDouble();
    case QMetaType::QString:
        return variant.toString().toStdString();
    default:
        return {};
    }
}

auto toParamMap(const QVariantMap &map) -> Core::ParamMap {
    Core::ParamMap out;
    for (auto it = map.cbegin(); it != map.cend(); ++it)
        out.emplace(it.key().toStdString(), toParamValue(it.value()));
    return out;
}

auto toCoreClip(const ClipData &clip) -> Core::Clip {
    Core::Clip out;
    out.id = Core::ClipId{clip.id};
    out.sceneId = Core::SceneId{clip.sceneId};
    out.type = clip.type.toStdString();
    out.layer = Core::LayerIndex{clip.layer};
    out.start = Core::FrameIndex{clip.startFrame};
    out.duration = Core::FrameCount{clip.durationFrames};
    out.clipByUpperObject = clip.clipByUpperObject;
    out.params = toParamMap(clip.params);
    for (const EffectModel *effect : clip.effects) {
        if (effect != nullptr)
            out.effects.push_back(toCoreEffect(*effect));
    }
    for (const AudioPluginState &plugin : clip.audioPlugins)
        out.audioPlugins.push_back({.id = plugin.id.toStdString(), .enabled = plugin.enabled, .params = toParamMap(plugin.params)});
    return out;
}

auto toCoreScene(const SceneData &scene) -> Core::Scene {
    Core::Scene out;
    out.id = Core::SceneId{scene.id};
    out.name = scene.name.toStdString();
    out.width = scene.width;
    out.height = scene.height;
    out.fps = scene.fps;
    out.totalFrames = Core::FrameCount{scene.totalFrames};
    out.start = Core::FrameIndex{scene.startFrame};
    out.duration = Core::FrameCount{scene.durationFrames};
    out.grid = {.mode = scene.gridMode.toStdString(), .bpm = scene.gridBpm, .offset = scene.gridOffset, .interval = scene.gridInterval, .subdivision = scene.gridSubdivision, .enableSnap = scene.enableSnap, .magneticSnapRange = scene.magneticSnapRange};
    for (const int layer : scene.lockedLayers)
        out.lockedLayers.insert(Core::LayerIndex{layer});
    for (const int layer : scene.hiddenLayers)
        out.hiddenLayers.insert(Core::LayerIndex{layer});
    for (const ClipData &clip : scene.clips) {
        if (!out.clips.insert(toCoreClip(clip)))
            qWarning() << "[document_convert] duplicate clip id ignored:" << clip.id << "scene" << scene.id;
    }
    return out;
}

} // namespace zexium::UI
