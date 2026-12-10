#include "candidates_box.h"

#include "../controls/shade.h"
#include "../texts.h"
#include "../theme/roles.h"
#include "paint.h"

#include <QFontMetrics>
#include <QMouseEvent>
#include <QPainter>
#include <algorithm>
#include <app_ffi.h>
#include <cmath>

namespace formula {

using namespace theme;

namespace {

// a cell: the label band's height and its words' room at the sides, the drawing band's height and the drawing's room
// around it, the narrowest and widest a cell gets, the hairline between cells
constexpr int LabelHeight = 22;
constexpr int LabelSide = 8;
constexpr int DrawingHeight = 58;
constexpr int DrawingSide = 12;
constexpr int DrawingRoom = 9;
constexpr int MinCellWidth = 64;
constexpr int MaxCellWidth = 240;
constexpr int Gap = 1;
constexpr int CellHeight = LabelHeight + DrawingHeight;
// the widest the strip gets
constexpr int MaxWidth = 840;
// the drawing's size in px; a single character larger; never smaller than the least (a drawing taller than its band
// is drawn smaller to fit it, not cut off)
constexpr double DrawingPx = 20;
constexpr double SinglePx = 30;
constexpr double LeastPx = 10;

QFont labelFont(bool current)
{
    return codeFont(current ? QFont::DemiBold : QFont::Normal, TextSizeMedium);
}

} // namespace

void CandidatesBox::ViewDeleter::operator()(TtView *view) const
{
    tt_view_free(view);
}

CandidatesBox::CandidatesBox(QWidget *parent) : controls::FloatingBox(parent)
{
    setMouseTracking(true);
    setCursor(Qt::PointingHandCursor);
}

CandidatesBox::~CandidatesBox() = default;

QString CandidatesBox::numberText(const Cell &cell)
{
    return cell.number > 0 ? QStringLiteral("%1.").arg(cell.number) : QString();
}

// A cell's drawing: at the drawing size, a single character at the larger size, and smaller where it would not fit
// the band's height.
TtView *CandidatesBox::drawingOf(const QString &preview, Letter letter)
{
    const QByteArray utf8 = preview.toUtf8();
    const auto make = [&](double px) {
        const TtViewOptions options{true, px, letter == Letter::Times ? TtLetter_Times : TtLetter_Cm};
        char *message = nullptr;
        TtView *view = tt_view_new(utf8.constData(), options, &message);
        tt_string_free(message);
        return view;
    };
    TtView *view = make(DrawingPx);
    if (!view) return nullptr;
    size_t count = 0;
    tt_view_items(view, &count);
    const TtExtent e = tt_view_extent(view);
    const double height = e.ascent + e.descent;
    const double room = DrawingHeight - 2 * DrawingRoom;
    double px = DrawingPx;
    if (count == 1) px = SinglePx;
    if (height * px / DrawingPx > room) px = std::max(LeastPx, DrawingPx * room / height);
    if (px == DrawingPx) return view;
    tt_view_free(view);
    return make(px);
}

void CandidatesBox::setCells(const QList<Cell> &cells, Letter letter)
{
    cells_ = cells;
    views_.clear();
    widths_.clear();
    // the bold label's width, so that the current one's fits too
    const QFontMetrics labels(labelFont(true));
    const QFontMetrics words(uiFont(QFont::Normal, TextSizeSmall));
    int current = 0;
    for (int i = 0; i < cells_.size(); ++i) {
        const Cell &cell = cells_[i];
        if (cell.current) current = i;
        TtView *view = cell.preview.isEmpty() ? nullptr : drawingOf(cell.preview, letter);
        views_.emplace_back(view);
        int drawing = words.horizontalAdvance(Texts::noPreview());
        if (view) {
            const TtExtent e = tt_view_extent(view);
            drawing = int(std::ceil(e.left + e.right));
        }
        const int label = labels.horizontalAdvance(numberText(cell) + cell.command);
        widths_.push_back(std::clamp(std::max(label + 2 * LabelSide, drawing + 2 * DrawingSide), MinCellWidth, MaxCellWidth));
    }
    // the current cell shows: the strip scrolls by whole cells
    first_ = std::clamp(first_, 0, std::max(0, int(cells_.size()) - 1));
    if (current < first_) first_ = current;
    while (current >= first_ + visibleCount()) ++first_;
    hovered_ = -1;
    resize(sizeHint());
    update();
}

int CandidatesBox::visibleCount() const
{
    int count = 0;
    int width = 0;
    for (int i = first_; i < int(widths_.size()); ++i) {
        width += (count > 0 ? Gap : 0) + widths_[i];
        if (count > 0 && width > MaxWidth) break;
        ++count;
    }
    return count;
}

int CandidatesBox::shownWidth() const
{
    const int count = visibleCount();
    int width = 0;
    for (int i = first_; i < first_ + count; ++i) width += widths_[i];
    return width + std::max(0, count - 1) * Gap;
}

QSize CandidatesBox::sizeHint() const
{
    return {shownWidth() + 2 * BoxFrame + BoxShadowOffset, CellHeight + BoxRule + BoxFrame + BoxShadowOffset};
}

int CandidatesBox::cellAt(const QPoint &point) const
{
    if (point.y() < BoxRule || point.y() >= BoxRule + CellHeight) return -1;
    int x = BoxFrame;
    const int count = visibleCount();
    for (int i = first_; i < first_ + count; ++i) {
        if (point.x() >= x && point.x() < x + widths_[i]) return i;
        x += widths_[i] + Gap;
    }
    return -1;
}

void CandidatesBox::paintEvent(QPaintEvent *event)
{
    FloatingBox::paintEvent(event);
    const Roles &r = roles();
    QPainter painter(this);
    painter.setRenderHint(QPainter::Antialiasing);
    const int count = visibleCount();
    const int last = first_ + count - 1;
    int x = BoxFrame;
    for (int i = first_; i <= last; ++i) {
        const Cell &cell = cells_[i];
        const int width = widths_[i];
        const QRectF labelBand(x, BoxRule, width, LabelHeight);
        const QRectF drawingBand(x, BoxRule + LabelHeight, width, DrawingHeight);
        // the hairline after the cell
        if (i < last) painter.fillRect(QRectF(x + width, BoxRule, Gap, CellHeight), r.line);
        x += width + Gap;
        // the label: on the window's grey over a hairline, the number faint and the command muted; the current one's
        // in ink, hanging from the box's top rule
        painter.fillRect(labelBand, cell.current ? r.primary : r.window);
        if (!cell.current)
            painter.fillRect(QRectF(labelBand.left(), labelBand.bottom() - 1, labelBand.width(), 1), r.line);
        painter.save();
        painter.setClipRect(labelBand);
        const QRectF words = labelBand.adjusted(LabelSide, 0, -LabelSide, 0);
        const QString number = numberText(cell);
        painter.setFont(labelFont(cell.current));
        QColor numberColour = cell.current ? r.onPrimary : r.codeFaint;
        if (cell.current) numberColour.setAlphaF(0.6f);
        painter.setPen(numberColour);
        painter.drawText(words, Qt::AlignLeft | Qt::AlignVCenter, number);
        painter.setPen(cell.current ? r.onPrimary : r.textMuted);
        painter.drawText(words.adjusted(painter.fontMetrics().horizontalAdvance(number), 0, 0, 0),
                         Qt::AlignLeft | Qt::AlignVCenter, cell.command);
        painter.restore();
        // the drawing on paper, centred; the dot screen under the pointer
        if (i == hovered_ && !cell.current) controls::paintShade(painter, drawingBand, controls::Shade::Dots);
        const QRectF drawing = drawingBand.adjusted(DrawingSide, 0, -DrawingSide, 0);
        if (TtView *view = views_[i].get()) {
            const TtExtent e = tt_view_extent(view);
            size_t itemCount = 0;
            const TtItem *items = tt_view_items(view, &itemCount);
            painter.save();
            painter.setClipRect(drawingBand);
            const double w = e.left + e.right;
            const double h = e.ascent + e.descent;
            painter.translate(drawing.center().x() - w / 2 + e.left, drawing.center().y() - h / 2 + e.ascent);
            paintItems(painter, items, itemCount, r.text);
            painter.restore();
        } else {
            painter.setPen(r.textMuted);
            painter.setFont(uiFont(QFont::Normal, TextSizeSmall));
            painter.drawText(drawing, Qt::AlignCenter, Texts::noPreview());
        }
        // the current one: ink sides down to the box's foot (over the hairlines; the box's own frame at the strip's ends)
        if (cell.current) {
            const QRectF cellRect = labelBand.united(drawingBand);
            if (i > first_) painter.fillRect(QRectF(cellRect.left() - Gap, cellRect.top(), BoxFrame, cellRect.height()), r.primary);
            if (i < last) painter.fillRect(QRectF(cellRect.right(), cellRect.top(), BoxFrame, cellRect.height()), r.primary);
        }
    }
}

void CandidatesBox::mousePressEvent(QMouseEvent *event)
{
    const int i = cellAt(event->position().toPoint());
    if (event->button() == Qt::LeftButton && i >= 0) emit picked(i);
}

void CandidatesBox::mouseMoveEvent(QMouseEvent *event)
{
    const int i = cellAt(event->position().toPoint());
    if (i != hovered_) {
        hovered_ = i;
        update();
    }
}

void CandidatesBox::leaveEvent(QEvent *)
{
    hovered_ = -1;
    update();
}

} // namespace formula
