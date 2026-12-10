#include <zexium/ui/legacy/effect_model.hpp>
#include <zexium/ui/param_reader.hpp>

namespace zexium::UI {

auto ParamReader::value(QLatin1StringView key) const -> QVariant {
    const QString name{key};
    QVariant evaluated = m_model.evaluatedParam(name, m_relFrame, m_fps);
    if (!evaluated.isValid() || evaluated.isNull()) {
        evaluated = m_model.params().value(name);
    }
    return evaluated;
}

auto ParamReader::number(QLatin1StringView key, float fallback) const -> float {
    bool ok = false;
    const double parsed = value(key).toDouble(&ok);
    return ok ? static_cast<float>(parsed) : fallback;
}

auto ParamReader::flag(QLatin1StringView key, bool fallback) const -> bool {
    const QVariant raw = value(key);
    return raw.isValid() ? raw.toBool() : fallback;
}

auto ParamReader::string(QLatin1StringView key, const QString &fallback) const -> QString {
    const QVariant raw = value(key);
    return raw.isValid() ? raw.toString() : fallback;
}

auto ParamReader::color(QLatin1StringView key, const QColor &fallback) const -> QColor {
    const QVariant raw = value(key);
    const QColor parsed = raw.metaType() == QMetaType::fromType<QColor>() ? raw.value<QColor>() : QColor::fromString(raw.toString());
    return parsed.isValid() ? parsed : fallback;
}

} // namespace zexium::UI
