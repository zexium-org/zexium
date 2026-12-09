#include "composite_snapshot.hpp"
#include "effect_model.hpp"
#include <QSequentialIterable>
#include <algorithm>
#include <array>
#include <cmath>

using namespace Qt::StringLiterals;

namespace zexium::UI {

namespace {

constexpr QLatin1StringView kTransformEffectId{"transform"};
constexpr QLatin1StringView kGroupEffectId{"GroupControl"};
constexpr QLatin1StringView kTextEffectId{"text"};

constexpr std::array<QStringView, 16> kBlendModeNames{u"通常",     u"スクリーン", u"乗算",         u"オーバーレイ", u"加算", u"減算",   u"比較（明）", u"比較（暗）",
                                                      u"色反転",   u"ソフトライト", u"ハードライト", u"差の絶対値",   u"色相", u"彩度", u"カラー",     u"輝度"};

auto findEffect(const QList<EffectModel *> &models, QLatin1StringView id) -> const EffectModel * {
    const auto it = std::ranges::find_if(models, [id](const EffectModel *model) -> bool { return model != nullptr && model->id() == id; });
    return it != models.cend() ? *it : nullptr;
}

auto evaluate(const EffectModel &model, QLatin1StringView key, int relFrame, double fps) -> QVariant {
    const QString name{key};
    QVariant value = model.evaluatedParam(name, relFrame, fps);
    if (!value.isValid() || value.isNull()) {
        value = model.params().value(name);
    }
    return value;
}

auto readParam(const EffectModel &model, QLatin1StringView key, int relFrame, double fps, float fallback) -> float {
    bool ok = false;
    const double number = evaluate(model, key, relFrame, fps).toDouble(&ok);
    return ok ? static_cast<float>(number) : fallback;
}

auto readFlag(const EffectModel &model, QLatin1StringView key, int relFrame, double fps, bool fallback) -> bool {
    const QVariant value = evaluate(model, key, relFrame, fps);
    return value.isValid() ? value.toBool() : fallback;
}

auto readString(const EffectModel &model, QLatin1StringView key, int relFrame, double fps, const QString &fallback) -> QString {
    const QVariant value = evaluate(model, key, relFrame, fps);
    return value.isValid() ? value.toString() : fallback;
}

auto readColor(const EffectModel &model, QLatin1StringView key, int relFrame, double fps, const QColor &fallback) -> QColor {
    const QVariant value = evaluate(model, key, relFrame, fps);
    const QColor parsed = value.metaType() == QMetaType::fromType<QColor>() ? value.value<QColor>() : QColor::fromString(value.toString());
    return parsed.isValid() ? parsed : fallback;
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
        .cx = read("cx"_L1, 0.0F),
        .cy = read("cy"_L1, 0.0F),
        .cz = read("cz"_L1, 0.0F),
        .blendMode = blendModeIndex(readString(model, "blendMode"_L1, relFrame, fps, QString())),
        .backfaceVisible = readFlag(model, "backfaceVisible"_L1, relFrame, fps, true),
    };
}

auto readTextStyle(const EffectModel &model, int relFrame, double fps) -> TextStyle {
    const TextStyle d;
    const auto number = [&](QLatin1StringView key, float fallback) -> float { return readParam(model, key, relFrame, fps, fallback); };
    const auto flag = [&](QLatin1StringView key, bool fallback) -> bool { return readFlag(model, key, relFrame, fps, fallback); };
    const auto color = [&](QLatin1StringView key, const QColor &fallback) -> QColor { return readColor(model, key, relFrame, fps, fallback); };
    return {
        .text = readString(model, "text"_L1, relFrame, fps, d.text),
        .fontFamily = readString(model, "fontFamily"_L1, relFrame, fps, d.fontFamily),
        .fontSize = number("fontSize"_L1, d.fontSize),
        .bold = flag("fontBold"_L1, d.bold),
        .italic = flag("fontItalic"_L1, d.italic),
        .letterSpacing = number("letterSpacing"_L1, d.letterSpacing),
        .lineSpacing = number("lineSpacing"_L1, d.lineSpacing),
        .alignment = static_cast<int>(std::lround(number("alignment"_L1, static_cast<float>(d.alignment)))),
        .color = color("color"_L1, d.color),
        .outlineEnabled = flag("outlineEnabled"_L1, d.outlineEnabled),
        .outlineColor = color("outlineColor"_L1, d.outlineColor),
        .outlineWidth = number("outlineWidth"_L1, d.outlineWidth),
        .shadowEnabled = flag("shadowEnabled"_L1, d.shadowEnabled),
        .shadowColor = color("shadowColor"_L1, d.shadowColor),
        .shadowOffsetX = number("shadowOffsetX"_L1, d.shadowOffsetX),
        .shadowOffsetY = number("shadowOffsetY"_L1, d.shadowOffsetY),
        .backgroundEnabled = flag("bgEnabled"_L1, d.backgroundEnabled),
        .backgroundColor = color("backgroundColor"_L1, d.backgroundColor),
        .backgroundRadius = number("backgroundRadius"_L1, d.backgroundRadius),
        .backgroundPaddingX = number("backgroundPaddingX"_L1, d.backgroundPaddingX),
        .backgroundPaddingY = number("backgroundPaddingY"_L1, d.backgroundPaddingY),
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

auto clipKindOf(const QString &type) -> ClipKind {
    if (type == "image"_L1) {
        return ClipKind::Image;
    }
    if (type == "video"_L1) {
        return ClipKind::Video;
    }
    if (type == "text"_L1) {
        return ClipKind::Text;
    }
    return ClipKind::Other;
}

auto blendModeIndex(const QString &name) -> int {
    const auto it = std::ranges::find(kBlendModeNames, QStringView(name));
    return it != kBlendModeNames.cend() ? static_cast<int>(std::distance(kBlendModeNames.cbegin(), it)) : 0;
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
        const QString type = clip.value(QStringLiteral("type")).toString();
        const ClipKind kind = clipKindOf(type);
        const EffectModel *text = kind == ClipKind::Text ? findEffect(models, kTextEffectId) : nullptr;
        snapshot.clips.push_back({
            .id = clip.value(QStringLiteral("id")).toInt(),
            .layer = layer,
            .startFrame = clip.value(QStringLiteral("startFrame")).toInt(),
            .durationFrames = clip.value(QStringLiteral("durationFrames")).toInt(),
            .type = type,
            .kind = kind,
            .clipByUpperObject = clip.value(QStringLiteral("clipByUpperObject")).toBool(),
            .transform = transform != nullptr ? readTransform(*transform, relFrame, source.fps) : TransformParams{},
            .text = text != nullptr ? readTextStyle(*text, relFrame, source.fps) : TextStyle{},
        });
    }

    std::ranges::sort(snapshot.groups, {}, &GroupSnapshot::layer);
    return snapshot;
}

} // namespace zexium::UI
