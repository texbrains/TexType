// The states every control shares: hover shows a dot screen; on, pressed and current a hatch. The controls paint
// the patterns themselves.
#pragma once

#include <QRectF>

class QPainter;

namespace controls {

// How a control's background is shaded.
enum class Shade {
    None,
    Dots,  // hover
    Hatch, // on, pressed, current
};

// How the pointer is shown, whatever it does: the gallery's states, a module being dragged.
enum class Shown {
    Live,
    Hovered,
    Pressed,
};

// Paints `shade` over `rect`, under the control's content.
void paintShade(QPainter &painter, const QRectF &rect, Shade shade);

} // namespace controls
