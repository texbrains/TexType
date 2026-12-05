#include "formula_field.h"

#include "../theme/roles.h"
#include "paint.h"

#include <QPainter>
#include <app_ffi.h>

namespace formula {

using namespace theme;

namespace {

// room around the formula's drawing, px
constexpr int Padding = 8;

} // namespace

void FormulaField::ViewDeleter::operator()(TtView *view) const
{
    tt_view_free(view);
}

FormulaField::FormulaField(QWidget *parent) : QWidget(parent) {}

FormulaField::~FormulaField() = default;

void FormulaField::setLatex(const QString &latex)
{
    latex_ = latex;
    layOut();
}

void FormulaField::setLetter(Letter letter)
{
    letter_ = letter;
    layOut();
}

void FormulaField::setFontSize(double px)
{
    fontSize_ = px;
    layOut();
}

void FormulaField::setDisplay(bool display)
{
    display_ = display;
    layOut();
}

void FormulaField::layOut()
{
    const QByteArray utf8 = latex_.toUtf8();
    const TtViewOptions options{display_, fontSize_, letter_ == Letter::Times ? TtLetter_Times : TtLetter_Cm};
    char *message = nullptr;
    view_.reset(tt_view_new(utf8.constData(), options, &message));
    error_ = message ? QString::fromUtf8(message) : QString();
    tt_string_free(message);
    updateGeometry();
    update();
}

QSize FormulaField::sizeHint() const
{
    if (!view_) return {2 * Padding, 2 * Padding};
    const TtExtent e = tt_view_extent(view_.get());
    return {qCeil(e.left + e.right) + 2 * Padding, qCeil(e.ascent + e.descent) + 2 * Padding};
}

void FormulaField::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.fillRect(rect(), roles().surface);
    if (!view_) return;
    const TtExtent e = tt_view_extent(view_.get());
    // the reference point: the left end of the baseline
    painter.translate(Padding + e.left, Padding + e.ascent);
    size_t count = 0;
    const TtItem *items = tt_view_items(view_.get(), &count);
    paintItems(painter, items, count, roles().text);
}

} // namespace formula
