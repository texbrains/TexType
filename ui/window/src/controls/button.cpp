#include "button.h"

#include "../theme/roles.h"

#include <QFontMetricsF>
#include <QPainter>

namespace controls {

using namespace theme;

namespace {
constexpr int TextPadding = 10;
} // namespace

Button::Button(Kind kind, QWidget *parent) : QAbstractButton(parent), kind_(kind)
{
    setAttribute(Qt::WA_Hover);
    setCursor(Qt::PointingHandCursor);
    setFocusPolicy(Qt::NoFocus);
    setSizePolicy(QSizePolicy::Fixed, QSizePolicy::Fixed);
}

Button *Button::forIcon(controls::Icon drawing, QWidget *parent)
{
    auto *button = new Button(Kind::Icon, parent);
    button->drawing_ = drawing;
    return button;
}

Button *Button::forPointer(bool column, QWidget *parent)
{
    auto *button = new Button(column ? Kind::PointerColumn : Kind::Pointer, parent);
    button->drawing_ = column ? controls::Icon::CaretRight : controls::Icon::CaretDown;
    return button;
}

Button *Button::forTab(const QString &label, QWidget *parent)
{
    auto *button = new Button(Kind::Text, parent);
    button->setText(label);
    return button;
}

Button *Button::forSecondary(const QString &label, QWidget *parent)
{
    auto *button = new Button(Kind::Secondary, parent);
    button->setText(label);
    return button;
}

Button *Button::forPrimary(const QString &label, QWidget *parent)
{
    auto *button = new Button(Kind::Primary, parent);
    button->setText(label);
    return button;
}

void Button::setCompact(controls::Icon drawing)
{
    drawing_ = drawing;
    compact_ = true;
    setToolTip(text());
    updateGeometry();
    update();
}

void Button::setPicture(std::function<void(QPainter &, const QRectF &, const QColor &)> paint)
{
    picture_ = std::move(paint);
    setToolTip(text());
    setAccessibleName(text());
    updateGeometry();
    update();
}

void Button::setApplying(std::optional<QColor> colour)
{
    applies_ = colour;
    update();
}

void Button::setActive(bool active)
{
    active_ = active;
    update();
}

void Button::setChosen(Chosen chosen)
{
    chosen_ = chosen;
    updateGeometry();
    update();
}

void Button::setBusy(bool busy)
{
    busy_ = busy;
    update();
}

void Button::setShown(Shown shown)
{
    shown_ = shown;
    update();
}

QSize Button::sizeHint() const
{
    if (compact_) return {IconButtonSize, IconButtonSize};
    if (picture_) return {IconButtonSize, IconButtonSize};
    switch (kind_) {
    case Kind::Icon: {
        // the same room round every drawing: a square icon's button is square, the logo's wider, type's narrower
        const qreal width = controls::iconSize(*drawing_, false).width() + (IconButtonSize - IconSize);
        return {qCeil(width), IconButtonSize};
    }
    case Kind::Pointer: return {PointerSize, IconButtonSize};
    case Kind::PointerColumn: return {IconButtonSize, PointerSize};
    case Kind::Text:
    case Kind::Secondary:
    case Kind::Primary: {
        // the widest weight the label takes, so a chosen tab does not change its width
        const QFontMetricsF metrics(uiFont(QFont::Bold, TextSizeSmall));
        return {qCeil(metrics.horizontalAdvance(text())) + 2 * TextPadding, ControlHeight};
    }
    }
    Q_UNREACHABLE();
}

Shade Button::shade(bool hovered, bool pressed) const
{
    const bool solid = kind_ == Kind::Primary || chosen_ == Chosen::Solid;
    const bool pointerKind = kind_ == Kind::Pointer || kind_ == Kind::PointerColumn;
    const bool hatchedWhenOn = kind_ == Kind::Icon || pointerKind || kind_ == Kind::Secondary;
    const bool hatchedWhenPressed = kind_ == Kind::Icon || kind_ == Kind::Text || kind_ == Kind::Secondary;
    if (solid || !isEnabled()) return Shade::None;
    if ((active_ && hatchedWhenOn) || (pressed && hatchedWhenPressed)) return Shade::Hatch;
    if (hovered) return Shade::Dots;
    return Shade::None;
}

void Button::paintEvent(QPaintEvent *)
{
    const Roles &r = roles();
    const bool live = shown_ == Shown::Live && isEnabled();
    const bool hovered = live ? underMouse() : shown_ != Shown::Live;
    const bool pressed = live ? isDown() : shown_ == Shown::Pressed;
    const bool solid = kind_ == Kind::Primary || chosen_ == Chosen::Solid;
    const bool pointerKind = kind_ == Kind::Pointer || kind_ == Kind::PointerColumn;
    const bool brackets = chosen_ == Chosen::Brackets && (kind_ == Kind::Icon || kind_ == Kind::Text);

    QColor colour = r.text;
    if (solid) colour = r.onPrimary;
    else if (pointerKind) colour = hovered || active_ ? r.text : r.textMuted;
    else if (kind_ == Kind::Text) colour = brackets ? r.text : r.textMuted;

    QFont::Weight weight = QFont::Normal;
    if (kind_ == Kind::Primary) weight = QFont::Bold;
    else if (kind_ == Kind::Secondary || (kind_ == Kind::Text && brackets)) weight = QFont::DemiBold;

    QPainter painter(this);
    if (!isEnabled()) painter.setOpacity(DisabledOpacity);
    const QRectF box = rect();
    if (solid) painter.fillRect(box, r.primary);
    paintShade(painter, box, shade(hovered, pressed));

    if (drawing_) {
        // an icon rises a little under the pointer and settles when pressed
        qreal rise = 0;
        if (kind_ == Kind::Icon || (kind_ == Kind::Secondary && compact_)) rise = pressed ? 1 : hovered ? -1 : 0;
        // a compact icon button draws at a column's width (the LaTeX logo)
        const bool small = pointerKind || (compact_ && kind_ == Kind::Icon);
        paintIcon(painter, box.translated(0, rise), *drawing_, colour, small, applies_);
    } else if (picture_) {
        picture_(painter, box, colour);
    } else {
        painter.setFont(uiFont(weight, TextSizeSmall));
        painter.setPen(colour);
        painter.drawText(box, Qt::AlignCenter, text());
    }

    if (brackets) {
        painter.setRenderHint(QPainter::Antialiasing);
        painter.setPen(QPen(r.mark, MarkWidth, Qt::SolidLine, Qt::SquareCap, Qt::MiterJoin));
        const qreal inset = MarkWidth / 2;
        const QRectF frame = box.adjusted(inset, inset, -inset, -inset);
        painter.drawPolyline(QPolygonF{{frame.left() + MarkArm, frame.top()}, frame.topLeft(), frame.bottomLeft(),
                                       {frame.left() + MarkArm, frame.bottom()}});
        painter.drawPolyline(QPolygonF{{frame.right() - MarkArm, frame.top()}, frame.topRight(),
                                       frame.bottomRight(), {frame.right() - MarkArm, frame.bottom()}});
    }
    if (busy_ && kind_ == Kind::Primary)
        painter.fillRect(QRectF(0, box.height() - BusyBar, box.width() * BusyFill, BusyBar), r.onPrimary);
}

} // namespace controls
