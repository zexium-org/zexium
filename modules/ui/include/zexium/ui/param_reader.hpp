#pragma once
#include <QColor>
#include <QLatin1StringView>
#include <QString>
#include <QVariant>

namespace zexium::UI {

class EffectModel;

/// EffectModel の 1 フレーム時点のパラメータ値を型付きで読む。GUI スレッド専用。
/// キーフレーム評価値が無効な場合は静的パラメータ、それも無い場合は fallback を返す。
class ParamReader {
  public:
    ParamReader(const EffectModel &model, int relFrame, double fps) : m_model(model), m_relFrame(relFrame), m_fps(fps) {}

    [[nodiscard]] auto number(QLatin1StringView key, float fallback) const -> float;
    [[nodiscard]] auto flag(QLatin1StringView key, bool fallback) const -> bool;
    [[nodiscard]] auto string(QLatin1StringView key, const QString &fallback) const -> QString;
    [[nodiscard]] auto color(QLatin1StringView key, const QColor &fallback) const -> QColor;
    [[nodiscard]] auto relativeFrame() const -> int { return m_relFrame; }

  private:
    [[nodiscard]] auto value(QLatin1StringView key) const -> QVariant;

    const EffectModel &m_model;
    int m_relFrame;
    double m_fps;
};

} // namespace zexium::UI
