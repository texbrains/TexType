#include "editor_field.h"

#include "../theme/roles.h"
#include "candidates_box.h"
#include "paint.h"

#include <QApplication>
#include <QInputMethod>
#include <QInputMethodEvent>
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
    setAttribute(Qt::WA_InputMethodEnabled);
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

QString EditorField::latex() const
{
    if (!editor_) return {};
    char *utf8 = tt_editor_latex(editor_.get());
    const QString latex = QString::fromUtf8(utf8);
    tt_string_free(utf8);
    return latex;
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

void EditorField::edited()
{
    updateGeometry();
    caretMoved();
    updateCandidates();
    QGuiApplication::inputMethod()->update(Qt::ImCursorRectangle);
}

void EditorField::updateCandidates()
{
    size_t count = 0;
    const TtCandidate *list = editor_ ? tt_editor_candidates(editor_.get(), &count) : nullptr;
    if (count == 0 || !hasFocus()) {
        if (candidates_) candidates_->hide();
        return;
    }
    if (!candidates_) {
        candidates_ = new CandidatesBox(window());
        connect(candidates_, &CandidatesBox::picked, this, [this](int index) {
            tt_editor_pick_candidate(editor_.get(), size_t(index));
            edited();
        });
    }
    QList<CandidatesBox::Cell> cells;
    for (size_t i = 0; i < count; ++i)
        cells.append({QString::fromUtf8(list[i].command), QString::fromUtf8(list[i].preview), int(list[i].number),
                      list[i].current});
    candidates_->setCells(cells, letter_);
    // centred on the caret, a small gap off its line: below it, or above where there is more room
    const QWidget *host = candidates_->parentWidget();
    const QRectF caret = caretRect();
    const QPoint top = mapTo(host, caret.topLeft().toPoint());
    const QPoint bottom = mapTo(host, caret.bottomLeft().toPoint());
    constexpr int Gap = 6;
    constexpr int Margin = 8;
    const QSize size = candidates_->size();
    const int x = qBound(Margin, top.x() - size.width() / 2, qMax(Margin, host->width() - Margin - size.width()));
    const int below = host->height() - Margin - (bottom.y() + Gap);
    const int above = top.y() - Gap - Margin;
    const int y = below >= size.height() || below >= above ? bottom.y() + Gap : top.y() - Gap - size.height();
    candidates_->move(x, qMax(Margin, y));
    candidates_->raise();
    candidates_->show();
}

QRectF EditorField::caretRect() const
{
    TtCaret caret;
    if (!editor_ || !tt_editor_caret(editor_.get(), &caret)) return {};
    return QRectF(QPointF(caret.x, caret.top) + origin(), QPointF(caret.x + 1, caret.bottom) + origin());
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
    // the input method's composition, underlined, right of the caret
    if (!preedit_.isEmpty()) {
        QFont font = painter.font();
        font.setPixelSize(qMax(1, qRound(em * 0.8)));
        font.setUnderline(true);
        painter.setFont(font);
        painter.setPen(roles().text);
        painter.drawText(QPointF(caret.x + bar, caret.bottom - (caret.bottom - caret.top) * 0.25), preedit_);
    }
}

void EditorField::keyPressEvent(QKeyEvent *event)
{
    if (!editor_) return QWidget::keyPressEvent(event);
    const Qt::KeyboardModifiers held = event->modifiers();
    const TtModifiers m{bool(held & Qt::ShiftModifier), bool(held & Qt::ControlModifier), bool(held & Qt::AltModifier)};
    TtKey key;
    switch (event->key()) {
    case Qt::Key_Left: key = TtKey_Left; break;
    case Qt::Key_Right: key = TtKey_Right; break;
    case Qt::Key_Up: key = TtKey_Up; break;
    case Qt::Key_Down: key = TtKey_Down; break;
    case Qt::Key_Home: key = TtKey_Home; break;
    case Qt::Key_End: key = TtKey_End; break;
    case Qt::Key_Tab: key = TtKey_Tab; break;
    case Qt::Key_Backtab: key = TtKey_Tab; break;
    case Qt::Key_Backspace: key = TtKey_Backspace; break;
    case Qt::Key_Delete: key = TtKey_Delete; break;
    case Qt::Key_Return:
    case Qt::Key_Enter: key = TtKey_Enter; break;
    case Qt::Key_Escape: key = TtKey_Escape; break;
    default: {
        // Ctrl with a letter (Ctrl+Z, Ctrl+Y): the letter, not the control character the key's text holds
        if (m.ctrl && event->key() >= Qt::Key_A && event->key() <= Qt::Key_Z) {
            tt_editor_char(editor_.get(), char32_t(U'a' + (event->key() - Qt::Key_A)), m);
            edited();
            return;
        }
        const QString text = event->text();
        if (text.isEmpty() || !text.at(0).isPrint()) return QWidget::keyPressEvent(event);
        // (the window has no rows: Enter's split and the row's alignment marker are a document's)
        for (const char32_t c : text.toUcs4()) tt_editor_char(editor_.get(), c, m);
        edited();
        return;
    }
    }
    // Backtab is Shift+Tab whatever the modifiers say
    const TtModifiers withShift{m.shift || event->key() == Qt::Key_Backtab, m.ctrl, m.alt};
    tt_editor_key(editor_.get(), key, withShift);
    edited();
}

void EditorField::inputMethodEvent(QInputMethodEvent *event)
{
    if (!editor_) return;
    if (!event->commitString().isEmpty()) {
        const QByteArray utf8 = event->commitString().toUtf8();
        tt_editor_commit(editor_.get(), utf8.constData());
    }
    preedit_ = event->preeditString();
    edited();
    event->accept();
}

QVariant EditorField::inputMethodQuery(Qt::InputMethodQuery query) const
{
    switch (query) {
    case Qt::ImEnabled: return editor_ != nullptr;
    case Qt::ImCursorRectangle: return caretRect();
    default: return QWidget::inputMethodQuery(query);
    }
}

void EditorField::mousePressEvent(QMouseEvent *event)
{
    if (!editor_ || event->button() != Qt::LeftButton) return;
    setFocus(Qt::MouseFocusReason);
    const QPointF p = formulaPoint(event->position());
    const bool triple = sinceDouble_.isValid() && sinceDouble_.elapsed() < QApplication::styleHints()->mouseDoubleClickInterval();
    sinceDouble_.invalidate();
    tt_editor_press(editor_.get(), p.x(), p.y(), triple ? 3 : 1, event->modifiers() & Qt::ShiftModifier);
    edited();
}

void EditorField::mouseDoubleClickEvent(QMouseEvent *event)
{
    if (!editor_ || event->button() != Qt::LeftButton) return;
    const QPointF p = formulaPoint(event->position());
    tt_editor_press(editor_.get(), p.x(), p.y(), 2, false);
    sinceDouble_.start();
    edited();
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
    edited();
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
    preedit_.clear();
    if (candidates_) candidates_->hide();
    blink_.stop();
    update();
}

bool EditorField::focusNextPrevChild(bool)
{
    // Tab moves inside the formula; it never moves the focus out of the field
    return false;
}

} // namespace formula
