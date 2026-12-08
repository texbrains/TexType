#include "source_completions.h"

#include "../controls/shade.h"
#include "../formula/paint.h"
#include "../theme/roles.h"

#include <QMouseEvent>
#include <QPainter>
#include <QWheelEvent>
#include <app_ffi.h>

namespace source {

using namespace theme;

namespace {

// today's list: 34 px rows, at most eight shown, 260 to 420 px wide; the number's column, the command, the drawing at
// most 190 px wide and 30 px high at 15 px
constexpr int ListRowHeight = 34;
constexpr int MaxShown = 8;
constexpr int MinWidth = 260;
constexpr int MaxWidth = 420;
constexpr int Side = 8;
constexpr int NumberWidth = 14;
constexpr int Gap = 12;
constexpr int DrawingWidth = 190;
constexpr int DrawingHeight = 30;
constexpr double DrawingPx = 15;

} // namespace

void SourceCompletions::ViewDeleter::operator()(TtView *view) const
{
    tt_view_free(view);
}

SourceCompletions::SourceCompletions(QWidget *parent) : controls::FloatingBox(parent)
{
    setMouseTracking(true);
    setCursor(Qt::PointingHandCursor);
}

SourceCompletions::~SourceCompletions() = default;

void SourceCompletions::setRows(const QList<Row> &rows, const QString &typed, formula::Letter letter)
{
    rows_ = rows;
    typed_ = typed;
    views_.clear();
    for (const Row &row : rows_) {
        // in text style: limits and fractions stay inside the row
        const QByteArray utf8 = (QStringLiteral("{\\textstyle ") + row.preview + QLatin1Char('}')).toUtf8();
        const TtViewOptions options{false, DrawingPx, letter == formula::Letter::Times ? TtLetter_Times : TtLetter_Cm};
        char *message = nullptr;
        TtView *view = row.preview.isEmpty() ? nullptr : tt_view_new(utf8.constData(), options, &message);
        tt_string_free(message);
        views_.emplace_back(view);
    }
    current_ = 0;
    first_ = 0;
    hovered_ = -1;
    resize(sizeHint());
    update();
}

void SourceCompletions::setCurrent(int index)
{
    if (rows_.isEmpty()) return;
    current_ = (index % int(rows_.size()) + int(rows_.size())) % int(rows_.size());
    if (current_ < first_) first_ = current_;
    if (current_ >= first_ + shownCount()) first_ = current_ - shownCount() + 1;
    update();
}

int SourceCompletions::numbered(int number) const
{
    const int index = current_ - current_ % PageSize + number - 1;
    return index < rows_.size() ? index : -1;
}

int SourceCompletions::shownCount() const
{
    return qMin(int(rows_.size()), MaxShown);
}

QSize SourceCompletions::sizeHint() const
{
    const QFontMetrics label(codeFont(QFont::Normal, TextSize));
    int widest = 0;
    for (const Row &row : rows_) widest = qMax(widest, label.horizontalAdvance(row.label));
    const int width = qBound(MinWidth, Side + NumberWidth + Gap + widest + Gap + DrawingWidth + Side, MaxWidth);
    return {width + 2 * BoxFrame + BoxShadowOffset, shownCount() * ListRowHeight + BoxRule + BoxFrame + BoxShadowOffset};
}

int SourceCompletions::rowAt(const QPoint &point) const
{
    const int row = (point.y() - BoxRule) / ListRowHeight;
    if (point.y() < BoxRule || row >= shownCount() || point.x() < BoxFrame || point.x() >= width() - BoxShadowOffset - BoxFrame)
        return -1;
    return first_ + row;
}

void SourceCompletions::paintEvent(QPaintEvent *event)
{
    FloatingBox::paintEvent(event);
    const Roles &r = roles();
    QPainter painter(this);
    painter.setRenderHint(QPainter::Antialiasing);
    const int inner = width() - BoxShadowOffset - 2 * BoxFrame;
    const int page = current_ - current_ % PageSize;
    for (int k = 0; k < shownCount(); ++k) {
        const int i = first_ + k;
        const QRectF row(BoxFrame, BoxRule + k * ListRowHeight, inner, ListRowHeight);
        if (i == current_) controls::paintShade(painter, row, controls::Shade::Hatch);
        else if (i == hovered_) controls::paintShade(painter, row, controls::Shade::Dots);
        painter.fillRect(QRectF(row.left(), row.bottom() - 1, row.width(), 1), r.line);
        const bool current = i == current_;
        if (i >= page && i < page + PageSize) {
            painter.setPen(current ? r.text : r.textMuted);
            painter.setFont(uiFont(QFont::DemiBold, TextSizeMedium));
            painter.drawText(QRectF(row.left() + Side, row.top(), NumberWidth, row.height()), Qt::AlignCenter,
                             QString::number(i - page + 1));
        }
        const QRectF drawing(row.right() - Side - DrawingWidth, row.center().y() - DrawingHeight / 2.0, DrawingWidth,
                             DrawingHeight);
        const QRectF label(row.left() + Side + NumberWidth + Gap, row.top(), drawing.left() - Gap - row.left() - Side - NumberWidth - Gap,
                           row.height());
        paintLabel(painter, label, rows_[i].label);
        // the drawing at the right, cut off rather than overflowing
        if (TtView *view = views_[size_t(i)].get()) {
            const TtExtent e = tt_view_extent(view);
            size_t count = 0;
            const TtItem *items = tt_view_items(view, &count);
            painter.save();
            painter.setClipRect(drawing);
            const double width = e.left + e.right;
            painter.translate(drawing.right() - width + e.left - 2, drawing.center().y() + (e.ascent - e.descent) / 2);
            formula::paintItems(painter, items, count, r.text);
            painter.restore();
        }
    }
}

void SourceCompletions::paintLabel(QPainter &painter, const QRectF &box, const QString &label) const
{
    // the typed letters found in order (case aside), underlined in bold
    QList<bool> matched(label.size(), false);
    for (int i = 0, k = 0; i < label.size() && k < typed_.size(); ++i)
        if (label[i].toLower() == typed_[k].toLower()) {
            matched[i] = true;
            ++k;
        }
    QFont plain = codeFont(QFont::Normal, TextSize);
    QFont strong = codeFont(QFont::DemiBold, TextSize);
    strong.setUnderline(true);
    painter.save();
    painter.setClipRect(box);
    painter.setPen(roles().text);
    qreal x = box.left();
    for (int i = 0; i < label.size();) {
        int end = i;
        while (end < label.size() && matched[end] == matched[i]) ++end;
        const QString part = label.mid(i, end - i);
        painter.setFont(matched[i] ? strong : plain);
        painter.drawText(QRectF(x, box.top(), box.right() - x, box.height()), Qt::AlignLeft | Qt::AlignVCenter, part);
        x += painter.fontMetrics().horizontalAdvance(part);
        i = end;
    }
    painter.restore();
}

void SourceCompletions::mousePressEvent(QMouseEvent *event)
{
    const int i = rowAt(event->position().toPoint());
    if (event->button() == Qt::LeftButton && i >= 0) emit picked(i);
}

void SourceCompletions::mouseMoveEvent(QMouseEvent *event)
{
    const int i = rowAt(event->position().toPoint());
    if (i != hovered_) {
        hovered_ = i;
        update();
    }
}

void SourceCompletions::leaveEvent(QEvent *)
{
    hovered_ = -1;
    update();
}

void SourceCompletions::wheelEvent(QWheelEvent *event)
{
    const int step = event->angleDelta().y() < 0 ? 1 : -1;
    first_ = qBound(0, first_ + step, qMax(0, int(rows_.size()) - shownCount()));
    update();
}

} // namespace source
