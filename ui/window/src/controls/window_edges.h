// The edges of a window without the system's frame (the formula panel): Windows asks where a point of the window is
// (WM_NCHITTEST); a point within `edge` logical pixels of a side is that side, so Windows shows the sizing arrows and
// resizes the window when it is dragged there, as it does a framed window's.
#pragma once

#include <QtGlobal>

namespace controls {

// For a window's native event (QWidget::nativeEvent): true with `result` set when `message` asks for a point on an
// edge; false otherwise (and off Windows).
bool resizeEdgeHit(const void *message, int edge, qreal scale, qintptr *result);

} // namespace controls
