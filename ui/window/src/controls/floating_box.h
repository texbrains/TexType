// The one box for everything that floats: menus, the colour menus, the matrix picker, the candidates, the source
// completions, the layout tray, a dragged module, messages. Paper, an ink frame with a heavier top rule, square, a
// hard grey offset shadow. Its parent places and sizes it; the look is the box's own. Its rows go into layout().
#pragma once

#include <QWidget>

namespace controls {

class FloatingBox : public QWidget {
    Q_OBJECT

public:
    explicit FloatingBox(QWidget *parent = nullptr);

protected:
    void paintEvent(QPaintEvent *event) override;
};

// A message over the foot of `window` for a few seconds (it deletes itself); the window's earlier one goes.
FloatingBox *showMessage(QWidget *window, const QString &text);
// Takes the window's message away (none: nothing happens).
void clearMessage(QWidget *window);
// The message `window` shows (empty: none).
QString messageOf(const QWidget *window);

} // namespace controls
