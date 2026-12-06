// A small formula drawn to fit a box (MathPreview's fit): laid out once by the engine at a base size, scaled to fill
// a share of the box at most this much larger, centred. The symbol panel's templates and the matrix picker's borders.
#pragma once

#include "formula_field.h"

#include <QRectF>
#include <QString>
#include <memory>

class QPainter;
class QColor;
struct TtView;

namespace formula {

class Picture {
public:
    Picture(const QString &latex, Letter letter, double basePx);
    ~Picture();
    Picture(Picture &&) noexcept;
    Picture &operator=(Picture &&) noexcept;

    // Draws it in `box`: as large as `inset` of the box allows, at most `maxScale` times its base size.
    void paint(QPainter &painter, const QRectF &box, const QColor &ink, double maxScale, double inset) const;

private:
    struct ViewDeleter {
        void operator()(TtView *view) const;
    };
    std::unique_ptr<TtView, ViewDeleter> view_;
};

} // namespace formula
