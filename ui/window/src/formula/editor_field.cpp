#include "editor_field.h"

#include "../theme/roles.h"
#include "paint.h"

#include <QApplication>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QPainter>
#include <QStyleHints>
#include <app_ffi.h>

namespace formula {

using namespace theme;

namespace {

// room around the formula, px
constexpr int Padding = 12;
// the caret blinks (on and off) at this pace, ms: today's editor's 1.05 s cycle
constexpr int BlinkMs = 525;

} // namespace

void EditorField::EditorDeleter::operator()(TtEditor *editor) const
{
    tt_editor_free(editor);
}

EditorField::EditorField(QWidget *parent) : QWidget(parent)
{
    setFocusPolicy(Qt::StrongFocus);
    setCursor(Qt::IBeamCursor);
    blink_.setInterval(BlinkMs);
    connect(&blink_, &QTimer::timeout, this, [this] {
        caretOn_ = !caretOn_;
        update();
    });
}

EditorField::~EditorField() = default;

void EditorField::setLatex(const QString &latex)
{
    latex_ = latex;
    rebuild();
}

void EditorField::setLetter(Letter letter)
{
    letter_ = letter;
    rebuild();
}

void EditorField::setFontSize(double px)
{
    fontSize_ = px;
    rebuild();
}

void EditorField::rebuild()
{
    const QByteArray utf8 = latex_.toUtf8();
    const TtEditorOptions options{true, fontSize_, letter_ == Letter::Times ? TtLetter_Times : TtLetter_Cm,
                                  devicePixelRatioF()};
    char *message = nullptr;
    editor_.reset(tt_editor_new(utf8.constData(), options, &message));
    error_ = message ? QString::fromUtf8(message) : QString();
    tt_string_free(message);
    updateGeometry();
    caretMoved();
}

QSize EditorField::sizeHint() const
{
    if (!editor_) return {2 * Padding, 2 * Padding};
    const TtExtent e = tt_editor_extent(editor_.get());
    return {qCeil(e.left + e.right) + 2 * Padding, qCeil(e.ascent + e.descent) + 2 * Padding};
}

QPointF EditorField::origin() const
{
    if (!editor_) return {Padding, Padding};
    const TtExtent e = tt_editor_extent(editor_.get());
    return {Padding + e.left, Padding + e.ascent};
}

QPointF EditorField::formulaPoint(const QPointF &point) const
{
    return point - origin();
}

void EditorField::caretMoved()
{
    // the caret shows at once after a key or a click, then blinks
    caretOn_ = true;
    if (hasFocus()) blink_.start();
    update();
}

void EditorField::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.fillRect(rect(), roles().surface);
    if (!editor_) return;
    painter.translate(origin());
    size_t count = 0;
    const TtRect *selection = tt_editor_selection(editor_.get(), &count);
    for (size_t i = 0; i < count; ++i)
        painter.fillRect(QRectF(QPointF(selection[i].x0, selection[i].y0), QPointF(selection[i].x1, selection[i].y1)),
                         roles().selection);
    const TtRect *markers = tt_editor_markers(editor_.get(), &count);
    for (size_t i = 0; i < count; ++i)
        painter.fillRect(QRectF(QPointF(markers[i].x0, markers[i].y0), QPointF(markers[i].x1, markers[i].y1)),
                         markers[i].selected ? roles().markerCurrent : roles().marker);
    const TtView *view = tt_editor_view(editor_.get());
    const TtItem *items = tt_view_items(view, &count);
    paintItems(painter, items, count, roles().text);

    TtCaret caret;
    if (!hasFocus() || !caretOn_ || !tt_editor_caret(editor_.get(), &caret)) return;
    // the bar: 0.08 em of the slot's size (2 to 10 px), centred on the boundary or left of it; the line under the
    // region: 0.05 em (1 to 6 px), the bar reaching down to its lower edge
    const double em = fontSize_ * caret.scale;
    const double bar = qBound(2.0, 0.08 * em, 10.0);
    const double line = qBound(1.0, 0.05 * em, 6.0);
    const double left = caret.left ? caret.x - bar : caret.x - bar / 2;
    const double bottom = caret.line ? caret.bottom + line : caret.bottom;
    painter.fillRect(QRectF(left, caret.top, bar, bottom - caret.top), roles().caret);
    if (caret.line)
        painter.fillRect(QRectF(caret.line_x0 - bar / 2, caret.bottom, caret.line_x1 - caret.line_x0 + bar, line), roles().caret);
}

void EditorField::keyPressEvent(QKeyEvent *event)
{
    if (!editor_) return QWidget::keyPressEvent(event);
    const bool shift = event->modifiers() & Qt::ShiftModifier;
    TtKey key;
    switch (event->key()) {
    case Qt::Key_Left: key = TtKey_Left; break;
    case Qt::Key_Right: key = TtKey_Right; break;
    case Qt::Key_Up: key = TtKey_Up; break;
    case Qt::Key_Down: key = TtKey_Down; break;
    case Qt::Key_Home: key = TtKey_Home; break;
    case Qt::Key_End: key = TtKey_End; break;
    case Qt::Key_Tab:
    case Qt::Key_Backtab: key = TtKey_Tab; break;
    default: return QWidget::keyPressEvent(event);
    }
    tt_editor_key(editor_.get(), key, shift || event->key() == Qt::Key_Backtab);
    caretMoved();
}

void EditorField::mousePressEvent(QMouseEvent *event)
{
    if (!editor_ || event->button() != Qt::LeftButton) return;
    setFocus(Qt::MouseFocusReason);
    const QPointF p = formulaPoint(event->position());
    const bool triple = sinceDouble_.isValid() && sinceDouble_.elapsed() < QApplication::styleHints()->mouseDoubleClickInterval();
    sinceDouble_.invalidate();
    tt_editor_press(editor_.get(), p.x(), p.y(), triple ? 3 : 1, event->modifiers() & Qt::ShiftModifier);
    caretMoved();
}

void EditorField::mouseDoubleClickEvent(QMouseEvent *event)
{
    if (!editor_ || event->button() != Qt::LeftButton) return;
    const QPointF p = formulaPoint(event->position());
    tt_editor_press(editor_.get(), p.x(), p.y(), 2, false);
    sinceDouble_.start();
    caretMoved();
}

void EditorField::mouseMoveEvent(QMouseEvent *event)
{
    // only while the left button is held: a free mouse never drags a selection along
    if (!editor_) return;
    if (!(event->buttons() & Qt::LeftButton)) {
        tt_editor_release(editor_.get());
        return;
    }
    const QPointF p = formulaPoint(event->position());
    tt_editor_drag(editor_.get(), p.x(), p.y());
    caretMoved();
}

void EditorField::mouseReleaseEvent(QMouseEvent *)
{
    if (editor_) tt_editor_release(editor_.get());
}

void EditorField::focusInEvent(QFocusEvent *event)
{
    QWidget::focusInEvent(event);
    caretMoved();
}

void EditorField::focusOutEvent(QFocusEvent *event)
{
    QWidget::focusOutEvent(event);
    blink_.stop();
    update();
}

bool EditorField::focusNextPrevChild(bool)
{
    // Tab moves inside the formula; it never moves the focus out of the field
    return false;
}

} // namespace formula
