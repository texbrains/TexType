// A box that opens over the window for a while (the size list, the colours, the right-click menu and its matrix
// picker): placed next to what opened it, kept inside the window; a press outside it (and outside what opened it) or
// Escape closes it. Its content goes into the box's layout; it deletes itself when closed.
#pragma once

#include "../controls/floating_box.h"

#include <QPointer>

namespace editor {

class Popup : public controls::FloatingBox {
    Q_OBJECT

public:
    // `opener`: the control that opened it (a press on it does not close the box, its own click does what it does).
    explicit Popup(QWidget *opener);
    ~Popup() override;

    // Next to the opener: below it or above, where there is more room (`beside`: right or left of it, towards the
    // window's middle).
    void openNear(bool beside);
    // At a window point (the right-click menu: a press on its opener closes it too), or right of another box (a
    // sub-menu), else left of it.
    void openAt(QPoint windowPoint);
    void openBeside(QWidget *box);
    // Escape and outside presses close it only through its parent menu (a sub-menu).
    void setParentPopup(Popup *parent) { parentPopup_ = parent; }

signals:
    void closed();

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;
    void closeEvent(QCloseEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;

private:
    void place(QPoint at);
    bool inside(QPoint global) const;

    QPointer<QWidget> opener_;
    QPointer<Popup> parentPopup_;
};

} // namespace editor
