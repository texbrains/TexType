#include "picture.h"

#include "paint.h"

#include <QPainter>
#include <app_ffi.h>

namespace formula {

void Picture::ViewDeleter::operator()(TtView *view) const
{
    tt_view_free(view);
}

Picture::Picture(const QString &latex, Letter letter, double basePx)
{
    const QByteArray utf8 = latex.toUtf8();
    const TtViewOptions options{true, basePx, letter == Letter::Times ? TtLetter_Times : TtLetter_Cm};
    char *message = nullptr;
    view_.reset(tt_view_new(utf8.constData(), options, &message));
    tt_string_free(message);
}

Picture::~Picture() = default;
Picture::Picture(Picture &&) noexcept = default;
Picture &Picture::operator=(Picture &&) noexcept = default;

void Picture::paint(QPainter &painter, const QRectF &box, const QColor &ink, double maxScale, double inset) const
{
    if (!view_) return;
    const TtExtent e = tt_view_extent(view_.get());
    const double width = e.left + e.right;
    const double height = e.ascent + e.descent;
    if (width <= 0 || height <= 0) return;
    const double scale = qMin(maxScale, qMin(inset * box.width() / width, inset * box.height() / height));
    size_t count = 0;
    const TtItem *items = tt_view_items(view_.get(), &count);
    painter.save();
    painter.setClipRect(box);
    painter.translate(box.center());
    painter.scale(scale, scale);
    painter.translate(-width / 2 + e.left, -height / 2 + e.ascent);
    paintItems(painter, items, count, ink);
    painter.restore();
}

} // namespace formula
