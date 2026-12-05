#include "formula_field.h"

#include "../theme/roles.h"

#include <QHash>
#include <QPainter>
#include <QPainterPath>
#include <app_ffi.h>

namespace formula {

using namespace theme;

namespace {

// room around the formula's drawing, px
constexpr int Padding = 8;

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

void FormulaField::ViewDeleter::operator()(TtView *view) const
{
    tt_view_free(view);
}

FormulaField::FormulaField(QWidget *parent) : QWidget(parent) {}

FormulaField::~FormulaField() = default;

void FormulaField::setLatex(const QString &latex)
{
    latex_ = latex;
    layOut();
}

void FormulaField::setLetter(Letter letter)
{
    letter_ = letter;
    layOut();
}

void FormulaField::setFontSize(double px)
{
    fontSize_ = px;
    layOut();
}

void FormulaField::setDisplay(bool display)
{
    display_ = display;
    layOut();
}

void FormulaField::layOut()
{
    const QByteArray utf8 = latex_.toUtf8();
    const TtViewOptions options{display_, fontSize_, letter_ == Letter::Times ? TtLetter_Times : TtLetter_Cm};
    char *message = nullptr;
    view_.reset(tt_view_new(utf8.constData(), options, &message));
    error_ = message ? QString::fromUtf8(message) : QString();
    tt_string_free(message);
    updateGeometry();
    update();
}

QSize FormulaField::sizeHint() const
{
    if (!view_) return {2 * Padding, 2 * Padding};
    const TtExtent e = tt_view_extent(view_.get());
    return {qCeil(e.left + e.right) + 2 * Padding, qCeil(e.ascent + e.descent) + 2 * Padding};
}

void FormulaField::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.fillRect(rect(), roles().surface);
    if (!view_) return;
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setRenderHint(QPainter::TextAntialiasing);
    const TtExtent e = tt_view_extent(view_.get());
    // the reference point: the left end of the baseline
    painter.translate(Padding + e.left, Padding + e.ascent);
    const QColor ink = roles().text;
    size_t count = 0;
    const TtItem *items = tt_view_items(view_.get(), &count);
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
}

} // namespace formula
