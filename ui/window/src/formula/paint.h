// Drawing an engine view (core/typeset's list of things to draw, through the app's C interface): glyph outlines,
// rules, system-font text and contour ovals, in px around the formula's reference point. The formula field and the
// editor field draw with it.
#pragma once

#include <QColor>
#include <cstddef>

class QPainter;
struct TtItem;

namespace formula {

// Draws `count` items; an item without a colour of its own takes `ink`.
void paintItems(QPainter &painter, const TtItem *items, size_t count, const QColor &ink);

} // namespace formula
