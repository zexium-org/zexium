#include <zexium/ui/text_rasterizer.hpp>
#include <QFont>
#include <QFontMetricsF>
#include <QPainter>
#include <QPainterPath>
#include <QStringList>
#include <algorithm>
#include <cmath>

namespace zexium::UI {

namespace {

constexpr int kMaxImageDimension = 16384;
constexpr int kBasePadding = 2;

auto makeFont(const TextStyle &style) -> QFont {
    QFont font(style.fontFamily);
    font.setPixelSize(std::max(1, static_cast<int>(std::lround(style.fontSize))));
    font.setBold(style.bold);
    font.setItalic(style.italic);
    font.setLetterSpacing(QFont::AbsoluteSpacing, style.letterSpacing);
    return font;
}

auto lineOffsetX(int alignment, qreal blockWidth, qreal lineWidth) -> qreal {
    if ((alignment & Qt::AlignRight) != 0) {
        return blockWidth - lineWidth;
    }
    if ((alignment & Qt::AlignHCenter) != 0) {
        return (blockWidth - lineWidth) / 2.0;
    }
    return 0.0;
}

} // namespace

auto rasterizeText(const TextStyle &style) -> QImage {
    const QFont font = makeFont(style);
    const QFontMetricsF metrics(font);
    const QStringList lines = style.text.split(QLatin1Char('\n'));
    const qreal lineHeight = style.lineSpacing > 0.0F ? style.lineSpacing : metrics.height();

    qreal blockWidth = 0.0;
    for (const QString &line : lines) {
        blockWidth = std::max(blockWidth, metrics.horizontalAdvance(line));
    }
    const qreal blockHeight = lineHeight * static_cast<qreal>(lines.size());

    const qreal outlinePad = style.outlineEnabled ? std::ceil(style.outlineWidth) + kBasePadding : kBasePadding;
    const qreal backgroundPadX = style.backgroundEnabled ? style.backgroundPaddingX : 0.0;
    const qreal backgroundPadY = style.backgroundEnabled ? style.backgroundPaddingY : 0.0;
    const int width = std::clamp(static_cast<int>(std::ceil(blockWidth + (outlinePad + backgroundPadX) * 2.0)), 1, kMaxImageDimension);
    const int height = std::clamp(static_cast<int>(std::ceil(blockHeight + (outlinePad + backgroundPadY) * 2.0)), 1, kMaxImageDimension);

    QImage layer(width, height, QImage::Format_RGBA8888_Premultiplied);
    layer.fill(Qt::transparent);
    {
        QPainter painter(&layer);
        painter.setRenderHints(QPainter::Antialiasing | QPainter::TextAntialiasing);
        const qreal originX = (width - blockWidth) / 2.0;
        const qreal originY = (height - blockHeight) / 2.0;
        QPainterPath path;
        for (qsizetype i = 0; i < lines.size(); ++i) {
            const qreal baseline = originY + lineHeight * static_cast<qreal>(i) + (lineHeight - metrics.height()) / 2.0 + metrics.ascent();
            path.addText(originX + lineOffsetX(style.alignment, blockWidth, metrics.horizontalAdvance(lines[i])), baseline, font, lines[i]);
        }
        if (style.outlineEnabled && style.outlineWidth > 0.0F) {
            painter.strokePath(path, QPen(style.outlineColor, static_cast<qreal>(style.outlineWidth) * 2.0, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        }
        painter.fillPath(path, style.color);
    }

    QImage output(width, height, QImage::Format_RGBA8888_Premultiplied);
    output.fill(Qt::transparent);
    QPainter painter(&output);
    painter.setRenderHint(QPainter::Antialiasing);
    if (style.backgroundEnabled) {
        painter.setPen(Qt::NoPen);
        painter.setBrush(style.backgroundColor);
        painter.drawRoundedRect(QRectF(0, 0, width, height), style.backgroundRadius, style.backgroundRadius);
    }
    if (style.shadowEnabled) {
        QImage shadow = layer;
        QPainter shadowPainter(&shadow);
        shadowPainter.setCompositionMode(QPainter::CompositionMode_SourceIn);
        shadowPainter.fillRect(shadow.rect(), style.shadowColor);
        shadowPainter.end();
        painter.drawImage(QPointF(style.shadowOffsetX, style.shadowOffsetY), shadow);
    }
    painter.drawImage(QPointF(0, 0), layer);
    return output;
}

} // namespace zexium::UI
