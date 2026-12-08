// The looks every control shares: hover shows a dot screen; on, pressed and current a hatch; the chosen one of a
// group stands between brackets; a notice is hatched under an ink rule. Whatever paints one of these calls here.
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
// Paints the chosen one's brackets just inside `rect`, over the control's content.
void paintBrackets(QPainter &painter, const QRectF &rect);
// Paints a notice's band over `rect`: the hatch, the ink rule along its top. Its words go over it.
void paintNotice(QPainter &painter, const QRectF &rect);

} // namespace controls
