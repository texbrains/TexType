#include "candidates_box.h"

#include "../controls/shade.h"
#include "../texts.h"
#include "../theme/roles.h"
#include "paint.h"

#include <QMouseEvent>
#include <QPainter>
#include <QTextOption>
#include <app_ffi.h>

namespace formula {

using namespace theme;

namespace {

// a cell (today's metrics): its width, the room above the drawing, the drawing's and the command's heights, the room
// below and at the sides
constexpr int CellWidth = 92;
constexpr int CellTop = 12;
constexpr int DrawingHeight = 50;
constexpr int CommandHeight = 28;
constexpr int CellBottom = 6;
constexpr int CellSide = 6;
constexpr int CellHeight = CellTop + DrawingHeight + CommandHeight + CellBottom;
// the widest the box gets
constexpr int MaxWidth = 780;
// the drawing's size: 1.15 of the 16 px page font
constexpr double DrawingPx = 18.4;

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

void CandidatesBox::setCells(const QList<Cell> &cells, Letter letter)
{
    cells_ = cells;
    views_.clear();
    for (const Cell &cell : cells_) {
        TtView *view = nullptr;
        if (!cell.preview.isEmpty()) {
            const QByteArray utf8 = cell.preview.toUtf8();
            const TtViewOptions options{true, DrawingPx, letter == Letter::Times ? TtLetter_Times : TtLetter_Cm};
            char *message = nullptr;
            view = tt_view_new(utf8.constData(), options, &message);
            tt_string_free(message);
        }
        views_.emplace_back(view);
    }
    // the current cell shows: the row scrolls by whole cells
    int current = 0;
    for (int i = 0; i < cells_.size(); ++i)
        if (cells_[i].current) current = i;
    const int shown = visibleCount();
    if (current < first_) first_ = current;
    if (current >= first_ + shown) first_ = current - shown + 1;
    first_ = qBound(0, first_, qMax(0, int(cells_.size()) - shown));
    hovered_ = -1;
    resize(sizeHint());
    update();
}

int CandidatesBox::visibleCount() const
{
    return qMin(int(cells_.size()), MaxWidth / CellWidth);
}

QSize CandidatesBox::sizeHint() const
{
    return {visibleCount() * CellWidth + 2 * BoxFrame + BoxShadowOffset,
            CellHeight + BoxRule + BoxFrame + BoxShadowOffset};
}

int CandidatesBox::cellAt(const QPoint &point) const
{
    if (point.y() < BoxRule || point.y() >= BoxRule + CellHeight) return -1;
    const int column = (point.x() - BoxFrame) / CellWidth;
    if (point.x() < BoxFrame || column >= visibleCount()) return -1;
    return first_ + column;
}

void CandidatesBox::paintEvent(QPaintEvent *event)
{
    FloatingBox::paintEvent(event);
    const Roles &r = roles();
    QPainter painter(this);
    painter.setRenderHint(QPainter::Antialiasing);
    const int shown = visibleCount();
    for (int column = 0; column < shown; ++column) {
        const int i = first_ + column;
        const Cell &cell = cells_[i];
        const QRectF box(BoxFrame + column * CellWidth, BoxRule, CellWidth, CellHeight);
        if (i == hovered_) controls::paintShade(painter, box, controls::Shade::Dots);
        // hairlines between the cells
        if (column + 1 < shown) painter.fillRect(QRectF(box.right() - 1, box.top(), 1, box.height()), r.line);
        // the current one between brackets
        if (cell.current) {
            QPen pen(r.mark, MarkWidth);
            pen.setCapStyle(Qt::FlatCap);
            painter.setPen(pen);
            const QRectF b = box.adjusted(3, 3, -3, -3);
            painter.drawPolyline(QPolygonF{{b.left() + MarkArm, b.top()}, b.topLeft(), b.bottomLeft(), {b.left() + MarkArm, b.bottom()}});
            painter.drawPolyline(QPolygonF{{b.right() - MarkArm, b.top()}, b.topRight(), b.bottomRight(), {b.right() - MarkArm, b.bottom()}});
        }
        const QColor ink = cell.current ? r.text : r.textMuted;
        const QFont::Weight weight = cell.current ? QFont::DemiBold : QFont::Normal;
        if (cell.number > 0) {
            painter.setPen(ink);
            painter.setFont(uiFont(weight, 10));
            painter.drawText(QRectF(box.left() + 10, box.top() + 4, 20, 12), Qt::AlignLeft | Qt::AlignTop,
                             QString::number(cell.number));
        }
        // the drawing, centred in its area and cut off rather than overflowing it
        const QRectF drawing(box.left() + CellSide, box.top() + CellTop, CellWidth - 2 * CellSide, DrawingHeight);
        if (TtView *view = views_[i].get()) {
            const TtExtent e = tt_view_extent(view);
            size_t count = 0;
            const TtItem *items = tt_view_items(view, &count);
            painter.save();
            painter.setClipRect(drawing);
            const double width = e.left + e.right;
            const double height = e.ascent + e.descent;
            painter.translate(drawing.center().x() - width / 2 + e.left, drawing.center().y() - height / 2 + e.ascent);
            paintItems(painter, items, count, r.text);
            painter.restore();
        } else {
            painter.setPen(r.textMuted);
            painter.setFont(uiFont(QFont::Normal, 12));
            painter.drawText(drawing, Qt::AlignCenter, Texts::noPreview());
        }
        // the command, on up to two lines, broken anywhere
        painter.setPen(ink);
        painter.setFont(codeFont(weight, 10.5));
        QTextOption option(Qt::AlignHCenter | Qt::AlignTop);
        option.setWrapMode(QTextOption::WrapAnywhere);
        const QRectF command(box.left() + CellSide, drawing.bottom(), CellWidth - 2 * CellSide, CommandHeight);
        painter.save();
        painter.setClipRect(command);
        painter.drawText(command, cell.command, option);
        painter.restore();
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
