#include "popup.h"

#include <QApplication>
#include <QKeyEvent>
#include <QMouseEvent>

namespace editor {

namespace {

// the gap between a box and what opened it, and the room it keeps from the window's edges
constexpr int Gap = 6;
constexpr int Margin = 6;

} // namespace

Popup::Popup(QWidget *opener) : controls::FloatingBox(opener->window()), opener_(opener)
{
    setAttribute(Qt::WA_DeleteOnClose);
    qApp->installEventFilter(this);
}

Popup::~Popup() = default;

void Popup::closeEvent(QCloseEvent *event)
{
    controls::FloatingBox::closeEvent(event);
    emit closed();
}

void Popup::place(QPoint at)
{
    adjustSize();
    const QWidget *window = parentWidget();
    const int x = qBound(Margin, at.x(), qMax(Margin, window->width() - width() - Margin));
    const int y = qBound(Margin, at.y(), qMax(Margin, window->height() - height() - Margin));
    move(x, y);
    controls::FloatingBox::show();
    raise();
}

void Popup::openNear(bool beside)
{
    adjustSize();
    const QWidget *window = parentWidget();
    const QRect r(opener_->mapTo(window, QPoint(0, 0)), opener_->size());
    if (beside) {
        const bool right = r.center().x() < window->width() / 2;
        return place({right ? r.right() + 1 + Gap : r.left() - width() - Gap, r.top()});
    }
    const int below = window->height() - r.bottom();
    const bool up = below < height() + 14 && r.top() > below;
    place({r.left(), up ? r.top() - height() - Gap : r.bottom() + 1 + Gap});
}

void Popup::openAt(QPoint windowPoint)
{
    // opened at a point of what opened it (the right-click menu on the rows): a press anywhere outside the box closes
    // it, on the rows too (they open the next menu)
    opener_.clear();
    place(windowPoint);
}

void Popup::openBeside(QWidget *box)
{
    adjustSize();
    const QWidget *window = parentWidget();
    const QRect r = box->geometry();
    const int x = r.right() + width() <= window->width() - Margin ? r.right() : r.left() - width() + 1;
    place({x, r.top()});
}

bool Popup::inside(QPoint global) const
{
    if (rect().contains(mapFromGlobal(global))) return true;
    if (opener_ && opener_->rect().contains(opener_->mapFromGlobal(global))) return true;
    // a sub-menu's press is inside its menu too
    for (const Popup *child : parentWidget()->findChildren<Popup *>())
        if (child->parentPopup_ == this && child->isVisible() && child->inside(global)) return true;
    return false;
}

void Popup::mousePressEvent(QMouseEvent *event)
{
    // a press no control in the box took stays in the box: it does not reach the window under it (the panel moves on
    // a press that reaches it, and the move would take the release from the box's control)
    event->accept();
}

bool Popup::eventFilter(QObject *, QEvent *event)
{
    if (!isVisible()) return false;
    if (event->type() == QEvent::MouseButtonPress) {
        const QPoint global = static_cast<QMouseEvent *>(event)->globalPosition().toPoint();
        if (!inside(global) && !(parentPopup_ && parentPopup_->inside(global))) close();
        return false;
    }
    if (event->type() == QEvent::KeyPress && static_cast<QKeyEvent *>(event)->key() == Qt::Key_Escape) {
        // a sub-menu closes first
        for (const Popup *child : parentWidget()->findChildren<Popup *>())
            if (child->parentPopup_ == this && child->isVisible()) return false;
        close();
        return true;
    }
    return false;
}

} // namespace editor
