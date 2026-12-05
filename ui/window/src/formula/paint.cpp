#include "paint.h"

#include <QHash>
#include <QPainter>
#include <QPainterPath>
#include <app_ffi.h>

namespace formula {

namespace {

// An outline as a path, font units (y up), read once per process.
const QPainterPath &outline(uint32_t id)
{
    static QHash<uint32_t, QPainterPath> paths;
    auto found = paths.constFind(id);
    if (found != paths.constEnd()) return *found;
    size_t count = 0;
    const TtPathCommand *commands = tt_outline(id, &count);
    QPainterPath path;
    path.setFillRule(Qt::WindingFill);
    for (size_t i = 0; i < count; ++i) {
        const TtPathCommand &c = commands[i];
        switch (c.verb) {
        case TtVerb_Move: path.moveTo(c.x1, c.y1); break;
        case TtVerb_Line: path.lineTo(c.x1, c.y1); break;
        case TtVerb_Cubic: path.cubicTo(c.x1, c.y1, c.x2, c.y2, c.x3, c.y3); break;
        case TtVerb_Quad: path.quadTo(c.x1, c.y1, c.x2, c.y2); break;
        case TtVerb_Close: path.closeSubpath(); break;
        }
    }
    return *paths.insert(id, path);
}

// An item's colour: its own (a CSS colour the formula gives) or the formula's.
QColor colourOf(const char *css, const QColor &formula)
{
    if (!css) return formula;
    const QColor colour = QColor::fromString(QLatin1StringView(css));
    if (!colour.isValid()) qWarning("the formula gives a colour Qt does not read: %s", css);
    return colour;
}

// System-font text is set at this size and scaled to the engine's (fractional) size.
constexpr int TextSetSize = 64;

} // namespace

void paintItems(QPainter &painter, const TtItem *items, size_t count, const QColor &ink)
{
    painter.save();
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setRenderHint(QPainter::TextAntialiasing);
    for (size_t i = 0; i < count; ++i) {
        const TtItem &item = items[i];
        const QColor colour = colourOf(item.color, ink);
        switch (item.kind) {
        case TtItemKind_Rule: painter.fillRect(QRectF(item.x, item.y, item.a, item.b), colour); break;
        case TtItemKind_Glyph: {
            painter.save();
            painter.translate(item.x, item.y);
            painter.scale(item.a, -item.a);
            painter.fillPath(outline(item.outline), colour);
            painter.restore();
            break;
        }
        case TtItemKind_Text: {
            QFont font;
            font.setFamilies({QString::fromUtf8(item.family)});
            font.setPixelSize(TextSetSize);
            font.setItalic(item.italic);
            font.setBold(item.bold);
            painter.save();
            painter.translate(item.x, item.y);
            painter.scale(item.a / TextSetSize, item.a / TextSetSize);
            painter.setFont(font);
            painter.setPen(colour);
            painter.drawText(QPointF(0, 0), QString::fromUtf8(item.text));
            painter.restore();
            break;
        }
        case TtItemKind_Oval:
            painter.setPen(QPen(colour, item.c));
            painter.setBrush(Qt::NoBrush);
            painter.drawEllipse(QPointF(item.x, item.y), item.a, item.b);
            break;
        }
    }
    painter.restore();
}

} // namespace formula
