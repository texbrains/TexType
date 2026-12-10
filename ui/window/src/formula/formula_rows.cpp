#include "formula_rows.h"

#include "../theme/roles.h"
#include "candidates_box.h"
#include "paint.h"

#include <QAbstractScrollArea>
#include <QApplication>
#include <QClipboard>
#include <QImage>
#include <QInputMethod>
#include <QInputMethodEvent>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeyEvent>
#include <QMimeData>
#include <QMouseEvent>
#include <QPainter>
#include <QScrollArea>
#include <QScrollBar>
#include <QStyleHints>
#include <app_ffi.h>

namespace formula {

using namespace theme;

namespace {

// the caret blinks (on and off) at this pace, ms: today's editor's 1.05 s cycle
constexpr int BlinkMs = 525;
// MFC's drag delay: a press on a selection held this long starts its drag
constexpr int DragDelayMs = 200;
// AxMath's edge scrolling: a band of 50 device pixels, a counter per axis in [-20, 20] stepping each 50 ms tick,
// scrolling 20 px from 5 on
constexpr int ScrollBandDevicePx = 50;
constexpr int ScrollCountLimit = 20;
constexpr int ScrollCountStart = 5;
constexpr int ScrollStepPx = 20;
constexpr int ScrollTickMs = 50;

// the clipboard's formats besides text
const QString LatexType = QStringLiteral("application/x-latex");
const QString MathMlType = QStringLiteral("application/mathml+xml");
const QString RowsType = QStringLiteral("application/x-kernel-multiline-latex");

TtModifiers modifiers(Qt::KeyboardModifiers held)
{
    return {bool(held & Qt::ShiftModifier), bool(held & Qt::ControlModifier), bool(held & Qt::AltModifier)};
}

} // namespace

void FormulaRows::RowsDeleter::operator()(TtRows *rows) const
{
    tt_rows_free(rows);
}

FormulaRows::FormulaRows(QWidget *parent) : QWidget(parent)
{
    setFocusPolicy(Qt::StrongFocus);
    setCursor(Qt::IBeamCursor);
    setAttribute(Qt::WA_InputMethodEnabled);
    blink_.setInterval(BlinkMs);
    connect(&blink_, &QTimer::timeout, this, [this] {
        caretOn_ = !caretOn_;
        update();
    });
    hold_.setSingleShot(true);
    hold_.setInterval(DragDelayMs);
    connect(&hold_, &QTimer::timeout, this, [this] {
        if (rows_) tt_rows_hold(rows_.get(), pressed_.x(), pressed_.y());
        update();
    });
    scroll_.setInterval(ScrollTickMs);
    connect(&scroll_, &QTimer::timeout, this, &FormulaRows::scrollTick);
}

FormulaRows::~FormulaRows() = default;

void FormulaRows::setLatex(const QString &latex)
{
    latex_ = latex;
    rebuild();
}

void FormulaRows::setLetter(Letter letter)
{
    letter_ = letter;
    rebuild();
}

void FormulaRows::setZoom(double zoom)
{
    zoom_ = zoom;
    if (rows_) tt_rows_set_zoom(rows_.get(), zoom_);
    edited();
}

void FormulaRows::rebuild()
{
    const QByteArray utf8 = latex_.toUtf8();
    const TtRowsOptions options{letter_ == Letter::Times ? TtLetter_Times : TtLetter_Cm, devicePixelRatioF()};
    char *message = nullptr;
    rows_.reset(tt_rows_new(utf8.constData(), options, &message));
    error_ = message ? QString::fromUtf8(message) : QString();
    tt_string_free(message);
    if (rows_) {
        tt_rows_set_zoom(rows_.get(), zoom_);
        applyInput();
    }
    edited();
}

void FormulaRows::setInput(const InputSwitches &input)
{
    input_ = input;
    if (rows_) applyInput();
}

void FormulaRows::applyInput()
{
    tt_rows_set_input(rows_.get(), TtInputSwitches{input_.escapes, input_.upright, input_.exitSuperscript, input_.exitSubscript,
                                                   input_.exitAccent, input_.exitFontCommand});
}

QString FormulaRows::latex() const
{
    if (!rows_) return {};
    char *utf8 = tt_rows_latex(rows_.get());
    const QString latex = QString::fromUtf8(utf8);
    tt_string_free(utf8);
    return latex;
}

QString FormulaRows::source() const
{
    if (!rows_) return {};
    char *utf8 = tt_rows_source(rows_.get());
    const QString text = QString::fromUtf8(utf8);
    tt_string_free(utf8);
    return text;
}

std::pair<FormulaRows::Draft, QString> FormulaRows::applySource(const QString &text)
{
    const QByteArray utf8 = text.toUtf8();
    const TtSourceDraft draft = tt_rows_apply_source(rows_.get(), utf8.constData());
    const Draft state = draft.state == TtSourceState_Applied ? Draft::Applied
                        : draft.state == TtSourceState_Preview ? Draft::Preview
                                                               : Draft::Unclosed;
    const QString error = draft.error ? QString::fromUtf8(draft.error) : QString();
    edited();
    return {state, error};
}

void FormulaRows::endPreview()
{
    if (!rows_ || !tt_rows_previewing(rows_.get())) return;
    tt_rows_end_preview(rows_.get());
    edited();
}

bool FormulaRows::previewing() const
{
    return rows_ && tt_rows_previewing(rows_.get());
}

QList<std::array<QString, 3>> FormulaRows::sourceCompletions(const QString &typed) const
{
    const QByteArray utf8 = typed.toUtf8();
    size_t count = 0;
    const TtCompletion *list = tt_rows_source_completions(rows_.get(), utf8.constData(), &count);
    QList<std::array<QString, 3>> out;
    for (size_t i = 0; i < count; ++i)
        out.append({QString::fromUtf8(list[i].label), QString::fromUtf8(list[i].text), QString::fromUtf8(list[i].preview)});
    return out;
}

void FormulaRows::setPreviewOnly(bool previewOnly)
{
    previewOnly_ = previewOnly;
    setCursor(previewOnly ? Qt::ArrowCursor : Qt::IBeamCursor);
    if (previewOnly && candidates_) candidates_->hide();
}

int FormulaRows::rowCount() const
{
    return rows_ ? int(tt_rows_count(rows_.get())) : 0;
}

void FormulaRows::relayout()
{
    if (!rows_) {
        frames_.clear();
        height_ = 0;
        return;
    }
    tt_rows_set_width(rows_.get(), width());
    frames_.resize(tt_rows_count(rows_.get()));
    height_ = tt_rows_frames(rows_.get(), frames_.data());
    // the widest row with the insets around it: a wider row (a long recognised one, a display with its \tag at TeX's
    // display width) scrolls sideways instead of being cut off
    double widest = 0;
    for (const TtRowFrame &f : frames_)
        widest = qMax(widest, f.rule_left + f.extent.left + f.extent.right + (width() - f.rule_right));
    const QSize least(qCeil(widest), qCeil(height_));
    if (minimumSize() != least) {
        setMinimumSize(least);
        updateGeometry();
    }
}

QSize FormulaRows::sizeHint() const
{
    return {480, qCeil(height_)};
}

void FormulaRows::resizeEvent(QResizeEvent *event)
{
    QWidget::resizeEvent(event);
    relayout();
}

QPointF FormulaRows::origin(size_t row) const
{
    return {frames_[row].x, frames_[row].baseline};
}

void FormulaRows::caretMoved()
{
    // the caret shows at once after a key or a click, then blinks
    caretOn_ = true;
    if (hasFocus()) blink_.start();
    update();
}

void FormulaRows::setAlignment(RowsAlignment alignment)
{
    if (!rows_) return;
    tt_rows_set_alignment(rows_.get(), alignment == RowsAlignment::Left    ? TtAlignment_Left
                                       : alignment == RowsAlignment::Right ? TtAlignment_Right
                                                                           : TtAlignment_Center);
    edited();
}

bool FormulaRows::insertTemplate(const QString &id)
{
    if (!rows_) return false;
    const QByteArray utf8 = id.toUtf8();
    const bool inserted = tt_rows_insert_template(rows_.get(), utf8.constData());
    edited();
    return inserted;
}

bool FormulaRows::insertMatrix(int rows, int columns, int border)
{
    if (!rows_) return false;
    const bool inserted = tt_rows_insert_matrix(rows_.get(), size_t(rows), size_t(columns), size_t(border));
    edited();
    return inserted;
}

bool FormulaRows::styleSelection(SelectionStyle style, std::optional<QColor> colour)
{
    if (!rows_) return false;
    const QByteArray name = colour ? colour->name().toUtf8() : QByteArray();
    const TtSelectionStyle kind = style == SelectionStyle::Bold     ? TtSelectionStyle_Bold
                                  : style == SelectionStyle::Italic ? TtSelectionStyle_Italic
                                  : style == SelectionStyle::Color  ? TtSelectionStyle_Color
                                                                    : TtSelectionStyle_Background;
    const bool changed = tt_rows_style(rows_.get(), kind, colour ? name.constData() : nullptr);
    edited();
    return changed;
}

void FormulaRows::setTypingStyle(bool bold, bool italic, std::optional<QColor> colour, std::optional<QColor> background)
{
    if (!rows_) return;
    const QByteArray c = colour ? colour->name().toUtf8() : QByteArray();
    const QByteArray b = background ? background->name().toUtf8() : QByteArray();
    tt_rows_set_typing_style(rows_.get(), bold, italic, colour ? c.constData() : nullptr, background ? b.constData() : nullptr);
}

bool FormulaRows::hasSelection() const
{
    return rows_ && tt_rows_has_selection(rows_.get());
}

bool FormulaRows::undo(bool redo)
{
    if (!rows_) return false;
    const bool done = tt_rows_undo(rows_.get(), redo);
    edited();
    return done;
}

bool FormulaRows::canUndo(bool redo) const
{
    return rows_ && tt_rows_can_undo(rows_.get(), redo);
}

void FormulaRows::edited()
{
    relayout();
    caretMoved();
    // the caret stays in view in the scroll area around the rows
    const QRectF caret = caretRect();
    if (caret.isValid() && hasFocus()) {
        for (QWidget *w = parentWidget(); w; w = w->parentWidget())
            if (auto *area = qobject_cast<QScrollArea *>(w)) {
                const QPoint at = mapTo(area->widget(), caret.center().toPoint());
                area->ensureVisible(at.x(), at.y(), qCeil(caret.width()) + 8, qCeil(caret.height() / 2) + 8);
                break;
            }
    }
    updateCandidates();
    QGuiApplication::inputMethod()->update(Qt::ImCursorRectangle);
    emit changed();
}

QRectF FormulaRows::caretRect() const
{
    TtCaret caret;
    if (!rows_ || !tt_rows_caret(rows_.get(), &caret)) return {};
    const QPointF o = origin(tt_rows_active(rows_.get()));
    return QRectF(QPointF(caret.x, caret.top) + o, QPointF(caret.x + 1, caret.bottom) + o);
}

void FormulaRows::updateCandidates()
{
    size_t count = 0;
    const TtCandidate *list = rows_ ? tt_rows_candidates(rows_.get(), &count) : nullptr;
    if (count == 0 || !hasFocus() || previewOnly_) {
        if (candidates_) candidates_->hide();
        return;
    }
    if (!candidates_) {
        candidates_ = new CandidatesBox(window());
        connect(candidates_, &CandidatesBox::picked, this, [this](int index) {
            tt_rows_pick_candidate(rows_.get(), size_t(index));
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

void FormulaRows::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    const Roles &r = roles();
    painter.fillRect(rect(), r.surface);
    if (!rows_) return;
    const size_t active = tt_rows_active(rows_.get());
    for (size_t row = 0; row < frames_.size(); ++row) {
        const TtRowFrame &f = frames_[row];
        // the hairline under the row
        painter.fillRect(QRectF(f.rule_left, f.top + f.height, f.rule_right - f.rule_left, 1), r.line);
        painter.save();
        painter.translate(origin(row));
        size_t count = 0;
        const TtRect *selection = tt_rows_selection(rows_.get(), row, &count);
        for (size_t i = 0; i < count; ++i)
            painter.fillRect(QRectF(QPointF(selection[i].x0, selection[i].y0), QPointF(selection[i].x1, selection[i].y1)),
                             r.selection);
        const TtRect *markers = tt_rows_markers(rows_.get(), row, &count);
        for (size_t i = 0; i < count; ++i)
            painter.fillRect(QRectF(QPointF(markers[i].x0, markers[i].y0), QPointF(markers[i].x1, markers[i].y1)),
                             markers[i].selected ? r.markerCurrent : r.marker);
        const TtItem *items = tt_view_items(tt_rows_view(rows_.get(), row), &count);
        paintItems(painter, items, count, r.text);
        painter.restore();
    }

    const double font = 54 * zoom_;
    // where a dragged selection would land: a caret bar
    size_t dropRow = 0;
    TtCaret drop;
    if (tt_rows_drop_caret(rows_.get(), &dropRow, &drop)) {
        const double bar = qBound(2.0, 0.08 * font * drop.scale, 10.0);
        painter.fillRect(QRectF(QPointF(drop.x - bar / 2, drop.top), QPointF(drop.x + bar / 2, drop.bottom)).translated(origin(dropRow)),
                         r.caret);
    }

    TtCaret caret;
    if (!hasFocus() || !caretOn_ || !tt_rows_caret(rows_.get(), &caret)) return;
    painter.translate(origin(active));
    // the bar: 0.08 em of the slot's size (2 to 10 px), centred on the boundary or left of it; the line under the
    // region: 0.05 em (1 to 6 px), the bar reaching down to its lower edge
    const double em = font * caret.scale;
    const double bar = qBound(2.0, 0.08 * em, 10.0);
    const double line = qBound(1.0, 0.05 * em, 6.0);
    const double left = caret.left ? caret.x - bar : caret.x - bar / 2;
    const double bottom = caret.line ? caret.bottom + line : caret.bottom;
    painter.fillRect(QRectF(left, caret.top, bar, bottom - caret.top), r.caret);
    if (caret.line)
        painter.fillRect(QRectF(caret.line_x0 - bar / 2, caret.bottom, caret.line_x1 - caret.line_x0 + bar, line), r.caret);
    // the input method's composition, underlined, right of the caret
    if (!preedit_.isEmpty()) {
        QFont preeditFont = painter.font();
        preeditFont.setPixelSize(qMax(1, qRound(em * 0.8)));
        preeditFont.setUnderline(true);
        painter.setFont(preeditFont);
        painter.setPen(r.text);
        painter.drawText(QPointF(caret.x + bar, caret.bottom - (caret.bottom - caret.top) * 0.25), preedit_);
    }
}

void FormulaRows::keyPressEvent(QKeyEvent *event)
{
    if (!rows_ || previewOnly_) return QWidget::keyPressEvent(event);
    if (event->key() == Qt::Key_Escape && tt_rows_dragging(rows_.get())) {
        tt_rows_cancel_drag(rows_.get());
        update();
        return;
    }
    if (event->matches(QKeySequence::Copy) || event->matches(QKeySequence::Cut)) return copy(event->matches(QKeySequence::Cut));
    if (event->matches(QKeySequence::Paste)) return paste();
    const TtModifiers m = modifiers(event->modifiers());
    const bool enter = event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter;
    if (enterInserts_ && enter && !m.alt) {
        // Shift+Enter: a new line, as Enter makes one where it does not insert
        if (m.shift && !m.ctrl) {
            tt_rows_key(rows_.get(), TtKey_Enter, TtModifiers{false, false, false});
            edited();
            return;
        }
        if (m.ctrl || !tt_rows_typing_command(rows_.get())) {
            emit insertWanted();
            return;
        }
    }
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
        // Ctrl with a letter (Ctrl+Z, Ctrl+A, Ctrl+G): the letter, not the control character the key's text holds
        if (m.ctrl && event->key() >= Qt::Key_A && event->key() <= Qt::Key_Z) {
            tt_rows_char(rows_.get(), char32_t(U'a' + (event->key() - Qt::Key_A)), m);
            edited();
            return;
        }
        const QString text = event->text();
        if (text.isEmpty() || !text.at(0).isPrint()) return QWidget::keyPressEvent(event);
        for (const char32_t c : text.toUcs4()) tt_rows_char(rows_.get(), c, m);
        edited();
        return;
    }
    }
    // Backtab is Shift+Tab whatever the modifiers say
    const TtModifiers withShift{m.shift || event->key() == Qt::Key_Backtab, m.ctrl, m.alt};
    tt_rows_key(rows_.get(), key, withShift);
    edited();
}

void FormulaRows::copy(bool cut)
{
    toClipboard(tt_rows_copy(rows_.get(), cut));
    if (cut) edited();
}

void FormulaRows::copyAll()
{
    if (rows_) toClipboard(tt_rows_copy_all(rows_.get()));
}

void FormulaRows::pasteText(const QString &text)
{
    const QByteArray utf8 = text.toUtf8();
    tt_rows_paste(rows_.get(), nullptr, nullptr, utf8.constData());
    edited();
}

void FormulaRows::insertRows(const QStringList &rows)
{
    if (rows.isEmpty()) return;
    const QByteArray json = QJsonDocument(QJsonObject{{QStringLiteral("version"), 1}, {QStringLiteral("lines"), QJsonArray::fromStringList(rows)}})
                                .toJson(QJsonDocument::Compact);
    const QByteArray first = rows.first().toUtf8();
    tt_rows_paste(rows_.get(), json.constData(), first.constData(), nullptr);
    edited();
}

void FormulaRows::toClipboard(const TtCopied &copied)
{
    auto *mime = new QMimeData;
    mime->setText(QString::fromUtf8(copied.text));
    if (copied.latex) mime->setData(LatexType, QByteArray(copied.latex));
    if (copied.mathml) mime->setData(MathMlType, QByteArray(copied.mathml));
    if (copied.rows) mime->setData(RowsType, QByteArray(copied.rows));
    QGuiApplication::clipboard()->setMimeData(mime);
}

void FormulaRows::paste()
{
    const QMimeData *mime = QGuiApplication::clipboard()->mimeData();
    if (!mime) return;
    const QByteArray rows = mime->data(RowsType);
    const QByteArray latex = mime->data(LatexType);
    const QByteArray text = mime->text().toUtf8();
    if (rows.isEmpty() && latex.isEmpty() && text.isEmpty()) {
        if (mime->hasImage()) emit imagePasted(qvariant_cast<QImage>(mime->imageData()));
        return;
    }
    const auto given = [](const QByteArray &b) { return b.isEmpty() ? nullptr : b.constData(); };
    tt_rows_paste(rows_.get(), given(rows), given(latex), given(text));
    edited();
}

void FormulaRows::inputMethodEvent(QInputMethodEvent *event)
{
    if (!rows_ || previewOnly_) return;
    if (!event->commitString().isEmpty()) {
        const QByteArray utf8 = event->commitString().toUtf8();
        tt_rows_commit(rows_.get(), utf8.constData());
    }
    preedit_ = event->preeditString();
    edited();
    event->accept();
}

QVariant FormulaRows::inputMethodQuery(Qt::InputMethodQuery query) const
{
    switch (query) {
    case Qt::ImEnabled: return rows_ != nullptr;
    case Qt::ImCursorRectangle: return caretRect();
    default: return QWidget::inputMethodQuery(query);
    }
}

bool FormulaRows::visible(const QPointF &point) const
{
    return visibleRegion().contains(point.toPoint());
}

void FormulaRows::mousePressEvent(QMouseEvent *event)
{
    if (!rows_) return;
    if (previewOnly_) {
        emit previewActivated();
        return;
    }
    // the right button cancels a drag (and opens no menu then)
    if (event->button() == Qt::RightButton && tt_rows_dragging(rows_.get())) {
        tt_rows_cancel_drag(rows_.get());
        update();
        return;
    }
    if (event->button() == Qt::RightButton) {
        setFocus(Qt::MouseFocusReason);
        emit menuRequested(event->position().toPoint());
        return;
    }
    if (event->button() != Qt::LeftButton) return;
    setFocus(Qt::MouseFocusReason);
    const QPointF p = event->position();
    const bool triple = sinceDouble_.isValid() && sinceDouble_.elapsed() < QApplication::styleHints()->mouseDoubleClickInterval();
    sinceDouble_.invalidate();
    tt_rows_press(rows_.get(), p.x(), p.y(), triple ? 3 : 1, event->modifiers() & Qt::ShiftModifier);
    pressed_ = pointer_ = p;
    if (tt_rows_dragging(rows_.get())) hold_.start();
    scrollCountX_ = scrollCountY_ = 0;
    scroll_.start();
    edited();
}

void FormulaRows::mouseDoubleClickEvent(QMouseEvent *event)
{
    if (!rows_ || previewOnly_ || event->button() != Qt::LeftButton) return;
    const QPointF p = event->position();
    tt_rows_press(rows_.get(), p.x(), p.y(), 2, false);
    sinceDouble_.start();
    edited();
}

void FormulaRows::mouseMoveEvent(QMouseEvent *event)
{
    // only while the left button is held: a free mouse never drags a selection along
    if (!rows_ || previewOnly_ || !(event->buttons() & Qt::LeftButton)) return;
    pointer_ = event->position();
    tt_rows_drag(rows_.get(), pointer_.x(), pointer_.y(), visible(pointer_));
    edited();
}

void FormulaRows::mouseReleaseEvent(QMouseEvent *event)
{
    hold_.stop();
    scroll_.stop();
    if (!rows_ || previewOnly_ || event->button() != Qt::LeftButton) return;
    const QPointF p = event->position();
    tt_rows_release(rows_.get(), p.x(), p.y(), event->modifiers() & Qt::ControlModifier, visible(p));
    edited();
}

void FormulaRows::scrollTick()
{
    QAbstractScrollArea *area = nullptr;
    for (QWidget *w = parentWidget(); w && !area; w = w->parentWidget()) area = qobject_cast<QAbstractScrollArea *>(w);
    if (!area || !rows_) return;
    const QWidget *view = area->viewport();
    const QPoint at = mapTo(view, pointer_.toPoint());
    const int band = qCeil(ScrollBandDevicePx / devicePixelRatioF());
    const bool inside = view->rect().contains(at);
    const auto step = [&](int value, int length, int count, const QScrollBar *bar) {
        if (!inside || bar->maximum() == bar->minimum()) return 0;
        const int direction = value < band ? -1 : value >= length - band ? 1 : 0;
        return direction ? qBound(-ScrollCountLimit, count + direction, ScrollCountLimit) : 0;
    };
    scrollCountX_ = step(at.x(), view->width(), scrollCountX_, area->horizontalScrollBar());
    scrollCountY_ = step(at.y(), view->height(), scrollCountY_, area->verticalScrollBar());
    const auto scroll = [](QScrollBar *bar, int count) {
        if (qAbs(count) < ScrollCountStart) return false;
        const int before = bar->value();
        bar->setValue(before + (count > 0 ? ScrollStepPx : -ScrollStepPx));
        return bar->value() != before;
    };
    const bool moved = scroll(area->horizontalScrollBar(), scrollCountX_) | scroll(area->verticalScrollBar(), scrollCountY_);
    if (!moved) return;
    // the rows moved under the pointer: the drag goes on from where it now points
    pointer_ = mapFrom(view, at);
    tt_rows_drag(rows_.get(), pointer_.x(), pointer_.y(), visible(pointer_));
    edited();
}

void FormulaRows::focusInEvent(QFocusEvent *event)
{
    QWidget::focusInEvent(event);
    caretMoved();
}

void FormulaRows::focusOutEvent(QFocusEvent *event)
{
    QWidget::focusOutEvent(event);
    preedit_.clear();
    if (candidates_) candidates_->hide();
    blink_.stop();
    update();
}

bool FormulaRows::focusNextPrevChild(bool)
{
    // Tab moves inside the formula; it never moves the focus out of the rows
    return false;
}

} // namespace formula
