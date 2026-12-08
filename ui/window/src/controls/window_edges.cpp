#include "window_edges.h"

#ifdef Q_OS_WIN
#include <windows.h>
#include <windowsx.h>
#endif

namespace controls {

bool resizeEdgeHit(const void *message, int edge, qreal scale, qintptr *result)
{
#ifdef Q_OS_WIN
    const MSG *msg = static_cast<const MSG *>(message);
    if (msg->message != WM_NCHITTEST) return false;
    // the point and the window in physical pixels
    RECT r{};
    GetWindowRect(msg->hwnd, &r);
    const int x = GET_X_LPARAM(msg->lParam);
    const int y = GET_Y_LPARAM(msg->lParam);
    const int within = qMax(1, qRound(edge * scale));
    const bool left = x < r.left + within;
    const bool right = x >= r.right - within;
    const bool top = y < r.top + within;
    const bool bottom = y >= r.bottom - within;
    LRESULT hit = HTNOWHERE;
    if (top) hit = left ? HTTOPLEFT : right ? HTTOPRIGHT : HTTOP;
    else if (bottom) hit = left ? HTBOTTOMLEFT : right ? HTBOTTOMRIGHT : HTBOTTOM;
    else if (left) hit = HTLEFT;
    else if (right) hit = HTRIGHT;
    if (hit == HTNOWHERE) return false;
    *result = hit;
    return true;
#else
    Q_UNUSED(message)
    Q_UNUSED(edge)
    Q_UNUSED(scale)
    Q_UNUSED(result)
    return false;
#endif
}

} // namespace controls
