#include "shade.h"

#include "../theme/roles.h"

#include <QPainter>
#include <QPainterPath>
#include <cmath>

namespace controls {

using namespace theme;

void paintShade(QPainter &painter, const QRectF &rect, Shade shade)
{
    if (shade == Shade::None) return;
    painter.save();
    painter.setClipRect(rect);
    painter.setRenderHint(QPainter::Antialiasing);
    if (shade == Shade::Dots) {
        // a dot in the middle of every cell whose middle lies inside, the cells counted from the control's corner
        const int columns = int(std::floor(rect.width() / DotCell + 0.5));
        const int rows = int(std::floor(rect.height() / DotCell + 0.5));
        QPainterPath dots;
        for (int row = 0; row < rows; ++row)
            for (int column = 0; column < columns; ++column)
                dots.addEllipse(QPointF(rect.left() + DotCell * (column + 0.5), rect.top() + DotCell * (row + 0.5)),
                                DotRadius, DotRadius);
        painter.fillPath(dots, roles().pattern);
    } else {
        // lines rising to the right, HatchPeriod apart measured across them: sqrt(2) times that along a row
        const qreal step = HatchPeriod * std::sqrt(2.0);
        painter.setPen(QPen(roles().pattern, HatchLine, Qt::SolidLine, Qt::FlatCap));
        for (qreal x = rect.left() - rect.height(); x < rect.right(); x += step)
            painter.drawLine(QPointF(x, rect.bottom()), QPointF(x + rect.height(), rect.top()));
    }
    painter.restore();
}

} // namespace controls
