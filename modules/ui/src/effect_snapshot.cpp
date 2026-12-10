#include <QColor>
#include <algorithm>
#include <array>
#include <cmath>
#include <zexium/ui/effect_snapshot.hpp>
#include <zexium/ui/legacy/effect_model.hpp>
#include <zexium/ui/param_reader.hpp>

using namespace Qt::StringLiterals;

namespace zexium::UI {

namespace {

constexpr float kPercent = 100.0F;
constexpr float kRadialStrengthScale = 2000.0F;
constexpr float kVibrationSpeedDivisor = 10.0F;
constexpr float kSrgbLinearThreshold = 0.04045F;
constexpr float kSrgbLinearDivisor = 12.92F;
constexpr float kSrgbOffset = 0.055F;
constexpr float kSrgbScale = 1.055F;
constexpr float kSrgbGamma = 2.4F;

using Resolver = EffectSnapshot (*)(const ParamReader &);

struct Descriptor {
    QLatin1StringView id;
    EffectKind kind;
    Resolver resolve;
};

auto scalarUniform(QLatin1StringView name, float value) -> UniformValue { return {.name = QString(name), .value = {value, 0.0F, 0.0F, 0.0F}}; }

auto scalarUniform(QLatin1StringView name, bool value) -> UniformValue { return scalarUniform(name, value ? 1.0F : 0.0F); }

auto vec2Uniform(QLatin1StringView name, float x, float y) -> UniformValue { return {.name = QString(name), .value = {x, y, 0.0F, 0.0F}}; }

auto toLinear(float channel) -> float { return channel <= kSrgbLinearThreshold ? channel / kSrgbLinearDivisor : std::pow((channel + kSrgbOffset) / kSrgbScale, kSrgbGamma); }

/// sRGB のストレートアルファ色をリニア RGB + アルファへ変換する。
auto linearColor(QLatin1StringView name, const QColor &color) -> UniformValue {
    return {.name = QString(name), .value = {toLinear(static_cast<float>(color.redF())), toLinear(static_cast<float>(color.greenF())), toLinear(static_cast<float>(color.blueF())), static_cast<float>(color.alphaF())}};
}

auto borderBlur(const ParamReader &p) -> EffectSnapshot {
    const float size = std::max(0.0F, p.number("size"_L1, 5.0F));
    const float aspect = std::clamp(p.number("aspect"_L1, 0.0F), -kPercent, kPercent);
    const float horizontal = aspect > 0.0F ? (kPercent - aspect) / kPercent : 1.0F;
    const float vertical = aspect < 0.0F ? (kPercent + aspect) / kPercent : 1.0F;
    return {.kind = EffectKind::BorderBlur, .uniforms = {scalarUniform("size"_L1, size * std::max(horizontal, vertical)), scalarUniform("blurAlpha"_L1, p.flag("blur_alpha"_L1, true))}};
}

auto chromaticAberration(const ParamReader &p) -> EffectSnapshot {
    return {.kind = EffectKind::ChromaticAberration,
            .uniforms = {vec2Uniform("redOffset"_L1, p.number("redX"_L1, 5.0F), p.number("redY"_L1, 0.0F)), vec2Uniform("greenOffset"_L1, p.number("greenX"_L1, 0.0F), p.number("greenY"_L1, 0.0F)),
                         vec2Uniform("blueOffset"_L1, p.number("blueX"_L1, -5.0F), p.number("blueY"_L1, 0.0F))}};
}

auto clipping(const ParamReader &p) -> EffectSnapshot {
    const float top = std::max(0.0F, p.number("top"_L1, 0.0F));
    const float bottom = std::max(0.0F, p.number("bottom"_L1, 0.0F));
    const float left = std::max(0.0F, p.number("left"_L1, 0.0F));
    const float right = std::max(0.0F, p.number("right"_L1, 0.0F));
    const bool centered = p.flag("center"_L1, false);
    return {.kind = EffectKind::Clipping,
            .uniforms = {scalarUniform("topVal"_L1, top), scalarUniform("bottomVal"_L1, bottom), scalarUniform("leftVal"_L1, left), scalarUniform("rightVal"_L1, right)},
            .offsetX = centered ? (right - left) / 2.0F : 0.0F,
            .offsetY = centered ? (bottom - top) / 2.0F : 0.0F};
}

auto colorCorrection(const ParamReader &p) -> EffectSnapshot {
    const auto ratio = [&p](QLatin1StringView key) -> float { return (p.number(key, kPercent) / kPercent) - 1.0F; };
    return {.kind = EffectKind::ColorCorrection,
            .uniforms = {scalarUniform("brightness"_L1, ratio("brightness"_L1)), scalarUniform("contrast"_L1, ratio("contrast"_L1)), scalarUniform("hue"_L1, p.number("hue"_L1, 0.0F)), scalarUniform("luminance"_L1, ratio("lightness"_L1)),
                         scalarUniform("saturation"_L1, ratio("saturation"_L1)), scalarUniform("saturate"_L1, p.flag("saturate"_L1, false))}};
}

auto diagonalClipping(const ParamReader &p) -> EffectSnapshot {
    return {.kind = EffectKind::DiagonalClipping,
            .uniforms = {scalarUniform("centerX"_L1, p.number("centerX"_L1, 0.0F)), scalarUniform("centerY"_L1, p.number("centerY"_L1, 0.0F)), scalarUniform("angle"_L1, p.number("angle"_L1, 0.0F)), scalarUniform("clipWidth"_L1, p.number("width"_L1, 0.0F)),
                         scalarUniform("blur"_L1, std::max(0.0F, p.number("blur"_L1, 0.0F)))}};
}

auto diffuseLight(const ParamReader &p) -> EffectSnapshot {
    return {.kind = EffectKind::DiffuseLight, .uniforms = {scalarUniform("strength"_L1, std::max(0.0F, p.number("strength"_L1, kPercent)) / kPercent), scalarUniform("diffusion"_L1, std::max(0.0F, p.number("diffusion"_L1, 10.0F)))}};
}

auto directionalBlur(const ParamReader &p) -> EffectSnapshot {
    return {.kind = EffectKind::DirectionalBlur, .uniforms = {scalarUniform("angle"_L1, p.number("angle"_L1, 0.0F)), scalarUniform("len"_L1, std::max(0.0F, p.number("length"_L1, 10.0F))), scalarUniform("fixedSize"_L1, p.flag("fixedSize"_L1, false))}};
}

auto dropShadow(const ParamReader &p) -> EffectSnapshot {
    const QColor color = p.color("color"_L1, QColor::fromRgba(0x80000000));
    return {.kind = EffectKind::DropShadow,
            .uniforms = {scalarUniform("radius"_L1, std::max(0.0F, p.number("radius"_L1, 10.0F))), scalarUniform("xOffset"_L1, p.number("x"_L1, 5.0F)), scalarUniform("yOffset"_L1, p.number("y"_L1, 5.0F)),
                         scalarUniform("strength"_L1, std::clamp(p.number("opacity"_L1, kPercent), 0.0F, kPercent) / kPercent), linearColor("shadowColor"_L1, color)}};
}

auto imageLoop(const ParamReader &p) -> EffectSnapshot {
    const auto count = [&p](QLatin1StringView key) -> float { return std::max(1.0F, std::round(p.number(key, 2.0F))); };
    return {.kind = EffectKind::ImageLoop,
            .uniforms = {scalarUniform("countX"_L1, count("countX"_L1)), scalarUniform("countY"_L1, count("countY"_L1)), scalarUniform("intervalX"_L1, p.number("intervalX"_L1, 0.0F)), scalarUniform("intervalY"_L1, p.number("intervalY"_L1, 0.0F)),
                         scalarUniform("mirror"_L1, p.flag("mirror"_L1, false))}};
}

auto lensBlur(const ParamReader &p) -> EffectSnapshot {
    return {.kind = EffectKind::LensBlur,
            .uniforms = {scalarUniform("radius"_L1, std::max(0.0F, p.number("radius"_L1, 10.0F))), scalarUniform("brightness"_L1, std::max(0.0F, p.number("brightness"_L1, 0.0F))), scalarUniform("fixedSize"_L1, p.flag("fixedSize"_L1, false))}};
}

auto mosaic(const ParamReader &p) -> EffectSnapshot { return {.kind = EffectKind::Mosaic, .uniforms = {scalarUniform("size"_L1, std::max(1.0F, p.number("size"_L1, 10.0F)))}}; }

auto motionBlur(const ParamReader &p) -> EffectSnapshot {
    return {.kind = EffectKind::MotionBlur,
            .uniforms = {scalarUniform("quality"_L1, std::clamp(p.number("quality"_L1, 16.0F), 1.0F, kPercent)), scalarUniform("shutterSpeed"_L1, std::clamp(p.number("shutterSpeed"_L1, 50.0F), 0.0F, kPercent)),
                         scalarUniform("velX"_L1, p.number("velX"_L1, 0.0F)), scalarUniform("velY"_L1, p.number("velY"_L1, 0.0F)), scalarUniform("trail"_L1, p.flag("trail"_L1, false))}};
}

auto pixelSorter(const ParamReader &p) -> EffectSnapshot {
    return {.kind = EffectKind::PixelSorter,
            .uniforms = {scalarUniform("blockSize"_L1, p.number("blockSize"_L1, 24.0F)), scalarUniform("minLuma"_L1, p.number("minLuma"_L1, 0.15F)), scalarUniform("maxLuma"_L1, p.number("maxLuma"_L1, 0.9F)),
                         scalarUniform("mixAmount"_L1, p.number("mix"_L1, 1.0F)), scalarUniform("direction"_L1, p.number("direction"_L1, 0.0F)), scalarUniform("reverse"_L1, p.flag("reverse"_L1, false))}};
}

auto radialBlur(const ParamReader &p) -> EffectSnapshot {
    return {.kind = EffectKind::RadialBlur,
            .uniforms = {scalarUniform("samples"_L1, p.number("samples"_L1, 10.0F)), scalarUniform("strength"_L1, std::max(0.0F, p.number("strength"_L1, 0.1F) * kRadialStrengthScale)), scalarUniform("centerX"_L1, p.number("x"_L1, 0.0F)),
                         scalarUniform("centerY"_L1, p.number("y"_L1, 0.0F)), scalarUniform("fixedSize"_L1, p.flag("fixedSize"_L1, false))}};
}

auto vibration(const ParamReader &p) -> EffectSnapshot {
    const float time = (static_cast<float>(p.relativeFrame()) * (p.number("speed"_L1, 20.0F) / kVibrationSpeedDivisor)) + p.number("seed"_L1, 0.0F);
    return {.kind = EffectKind::Vibration, .uniforms = {scalarUniform("xStrength"_L1, p.number("x"_L1, 10.0F)), scalarUniform("yStrength"_L1, p.number("y"_L1, 10.0F)), scalarUniform("time"_L1, time)}};
}

constexpr std::array kDescriptors{
    Descriptor{"border_blur"_L1, EffectKind::BorderBlur, borderBlur},
    Descriptor{"chromatic_aberration"_L1, EffectKind::ChromaticAberration, chromaticAberration},
    Descriptor{"clipping"_L1, EffectKind::Clipping, clipping},
    Descriptor{"color_correction"_L1, EffectKind::ColorCorrection, colorCorrection},
    Descriptor{"diagonal_clipping"_L1, EffectKind::DiagonalClipping, diagonalClipping},
    Descriptor{"diffuse_light"_L1, EffectKind::DiffuseLight, diffuseLight},
    Descriptor{"directional_blur"_L1, EffectKind::DirectionalBlur, directionalBlur},
    Descriptor{"drop_shadow"_L1, EffectKind::DropShadow, dropShadow},
    Descriptor{"image_loop"_L1, EffectKind::ImageLoop, imageLoop},
    Descriptor{"lens_blur"_L1, EffectKind::LensBlur, lensBlur},
    Descriptor{"mosaic"_L1, EffectKind::Mosaic, mosaic},
    Descriptor{"motion_blur"_L1, EffectKind::MotionBlur, motionBlur},
    Descriptor{"pixelsorter"_L1, EffectKind::PixelSorter, pixelSorter},
    Descriptor{"radial_blur"_L1, EffectKind::RadialBlur, radialBlur},
    Descriptor{"vibration"_L1, EffectKind::Vibration, vibration},
};
static_assert(kDescriptors.size() == kEffectKindCount);

} // namespace

auto resolveEffect(const EffectModel &model, int relFrame, double fps) -> std::optional<EffectSnapshot> {
    const QString id = model.id();
    const auto it = std::ranges::find_if(kDescriptors, [&id](const Descriptor &descriptor) -> bool { return id == descriptor.id; });
    if (it == kDescriptors.cend()) {
        return std::nullopt;
    }
    return it->resolve(ParamReader(model, relFrame, fps));
}

} // namespace zexium::UI
