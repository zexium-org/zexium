#pragma once
#include <QColor>
#include <QString>

namespace zexium::UI {

struct TextStyle {
    QString text;
    QString fontFamily = QStringLiteral("sans-serif");
    float fontSize = 48.0F;
    bool bold = false;
    bool italic = false;
    float letterSpacing = 0.0F;
    float lineSpacing = 0.0F;
    int alignment = Qt::AlignHCenter;
    QColor color{Qt::white};
    bool outlineEnabled = false;
    QColor outlineColor{Qt::black};
    float outlineWidth = 2.0F;
    bool shadowEnabled = false;
    QColor shadowColor{0x00, 0x00, 0x00, 0x80};
    float shadowOffsetX = 5.0F;
    float shadowOffsetY = 5.0F;
    bool backgroundEnabled = false;
    QColor backgroundColor{0x00, 0x00, 0x00, 0x80};
    float backgroundRadius = 10.0F;
    float backgroundPaddingX = 20.0F;
    float backgroundPaddingY = 10.0F;

    auto operator==(const TextStyle &) const -> bool = default;
};

} // namespace zexium::UI
