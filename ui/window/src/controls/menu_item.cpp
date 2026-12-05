#include "menu_item.h"

#include "../theme/roles.h"

#include <QFontMetricsF>
#include <QPainter>

namespace controls {

using namespace theme;

namespace {
constexpr int PaddingLeft = 8;
constexpr int PaddingRight = 10;
constexpr int Gap = 9;
} // namespace

MenuItem::MenuItem(const QString &label, QWidget *parent) : QAbstractButton(parent)
{
    setText(label);
    setAttribute(Qt::WA_Hover);
    setCursor(Qt::PointingHandCursor);
    setFocusPolicy(Qt::NoFocus);
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
}

void MenuItem::setIcon(controls::Icon drawing)
{
    drawing_ = drawing;
    update();
}

void MenuItem::setApplying(std::optional<QColor> colour)
{
    applies_ = colour;
    update();
}

void MenuItem::setOpens(bool opens)
{
    opens_ = opens;
    update();
}

void MenuItem::setOn(bool on)
{
    on_ = on;
    update();
}

void MenuItem::setLast(bool last)
{
    last_ = last;
    update();
}

void MenuItem::setShown(Shown shown)
{
    shown_ = shown;
    update();
}

QSize MenuItem::sizeHint() const
{
    const QFontMetricsF metrics(uiFont(QFont::Normal, TextSizeSmall));
    qreal width = PaddingLeft + metrics.horizontalAdvance(text()) + PaddingRight;
    if (drawing_) width += controls::iconSize(*drawing_, false).width() + Gap;
    if (opens_) width += IconSizeSmall + Gap;
    return {qCeil(width), RowHeight};
}

void MenuItem::paintEvent(QPaintEvent *)
{
    const Roles &r = roles();
    const bool live = shown_ == Shown::Live;
    const bool hovered = live ? underMouse() : true;
    const bool pressed = live ? isDown() : shown_ == Shown::Pressed;
    const Shade shade = on_ || pressed ? Shade::Hatch : hovered ? Shade::Dots : Shade::None;

    QPainter painter(this);
    const QRectF row = rect();
    paintShade(painter, row, shade);
    if (!last_) painter.fillRect(QRectF(0, row.height() - 1, row.width(), 1), r.line);

    qreal x = PaddingLeft;
    if (drawing_) {
        const qreal width = controls::iconSize(*drawing_, false).width();
        paintIcon(painter, QRectF(x, 0, width, row.height()), *drawing_, r.text, false, applies_);
        x += width + Gap;
    }
    qreal end = row.width() - PaddingRight;
    if (opens_) {
        paintIcon(painter, QRectF(end - IconSizeSmall, 0, IconSizeSmall, row.height()), Icon::CaretRight,
                  r.textMuted, true);
        end -= IconSizeSmall + Gap;
    }
    painter.setFont(uiFont(QFont::Normal, TextSizeSmall));
    painter.setPen(r.text);
    painter.drawText(QRectF(x, 0, end - x, row.height()), Qt::AlignVCenter | Qt::AlignLeft, text());
}

} // namespace controls
