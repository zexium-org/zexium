#include <QSequentialIterable>
#include <algorithm>
#include <array>
#include <cmath>
#include <zexium/ui/composite_snapshot.hpp>
#include <zexium/ui/legacy/effect_model.hpp>
#include <zexium/ui/param_reader.hpp>

using namespace Qt::StringLiterals;

namespace zexium::UI {

namespace {

constexpr QLatin1StringView kTransformEffectId{"transform"};
constexpr QLatin1StringView kGroupEffectId{"GroupControl"};
constexpr QLatin1StringView kTextEffectId{"text"};

constexpr std::array<QStringView, 16> kBlendModeNames{u"通常", u"スクリーン", u"乗算", u"オーバーレイ", u"加算", u"減算", u"比較（明）", u"比較（暗）", u"色反転", u"ソフトライト", u"ハードライト", u"差の絶対値", u"色相", u"彩度", u"カラー", u"輝度"};

auto findEffect(const QList<EffectModel *> &models, QLatin1StringView id) -> const EffectModel * {
    const auto it = std::ranges::find_if(models, [id](const EffectModel *model) -> bool { return model != nullptr && model->id() == id; });
    return it != models.cend() ? *it : nullptr;
}

auto readTransform(const ParamReader &reader) -> TransformParams {
    const auto read = [&reader](QLatin1StringView key, float fallback) -> float { return reader.number(key, fallback); };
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
        .blendMode = blendModeIndex(reader.string("blendMode"_L1, QString())),
        .backfaceVisible = reader.flag("backfaceVisible"_L1, true),
    };
}

auto readTextStyle(const ParamReader &reader) -> TextStyle {
    const TextStyle d;
    const auto number = [&reader](QLatin1StringView key, float fallback) -> float { return reader.number(key, fallback); };
    const auto flag = [&reader](QLatin1StringView key, bool fallback) -> bool { return reader.flag(key, fallback); };
    const auto color = [&reader](QLatin1StringView key, const QColor &fallback) -> QColor { return reader.color(key, fallback); };
    return {
        .text = reader.string("text"_L1, d.text),
        .fontFamily = reader.string("fontFamily"_L1, d.fontFamily),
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

/// 有効なフィルターエフェクトをチェーン順に解決して clip へ追加し、平行移動量を合算する。
void appendEffects(ClipSnapshot &clip, const QList<EffectModel *> &models, int relFrame, double fps) {
    for (const EffectModel *model : models) {
        if (model == nullptr || !model->isEnabled()) {
            continue;
        }
        std::optional<EffectSnapshot> effect = resolveEffect(*model, relFrame, fps);
        if (!effect) {
            continue;
        }
        clip.offsetX += effect->offsetX;
        clip.offsetY += effect->offsetY;
        clip.effects.push_back(std::move(*effect));
    }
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
    if (!raw.canConvert<QVariantList>()) {
        return models;
    }
    for (const QVariant &entry : raw.toList()) {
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
            const int layerCount = std::max(1, static_cast<int>(ParamReader(*group, relFrame, source.fps).number("layerCount"_L1, 1.0F)));
            snapshot.groups.push_back({.layer = layer, .layerCount = layerCount, .transform = readTransform(ParamReader(*group, relFrame, source.fps))});
            continue;
        }
        if (!isClipVisible(source, clip)) {
            continue;
        }
        const EffectModel *transform = findEffect(models, kTransformEffectId);
        const QString type = clip.value(QStringLiteral("type")).toString();
        const ClipKind kind = clipKindOf(type);
        const EffectModel *text = kind == ClipKind::Text ? findEffect(models, kTextEffectId) : nullptr;
        ClipSnapshot entryClip{
            .id = clip.value(QStringLiteral("id")).toInt(),
            .layer = layer,
            .startFrame = clip.value(QStringLiteral("startFrame")).toInt(),
            .durationFrames = clip.value(QStringLiteral("durationFrames")).toInt(),
            .type = type,
            .kind = kind,
            .clipByUpperObject = clip.value(QStringLiteral("clipByUpperObject")).toBool(),
            .transform = transform != nullptr ? readTransform(ParamReader(*transform, relFrame, source.fps)) : TransformParams{},
            .text = text != nullptr ? readTextStyle(ParamReader(*text, relFrame, source.fps)) : TextStyle{},
        };
        appendEffects(entryClip, models, relFrame, source.fps);
        snapshot.clips.push_back(std::move(entryClip));
    }

    std::ranges::sort(snapshot.groups, {}, &GroupSnapshot::layer);
    return snapshot;
}

} // namespace zexium::UI
