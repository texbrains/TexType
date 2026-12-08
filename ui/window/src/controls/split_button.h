// An icon with the pointer that opens its choices: in a row the pointer at its right, in a column under it. The window
// connects both buttons.
#pragma once

#include "icons.h"

#include <QWidget>

namespace controls {

class Button;

class SplitButton : public QWidget {
    Q_OBJECT

public:
    SplitButton(controls::Icon drawing, Qt::Orientation orientation, QWidget *parent = nullptr);

    Button *icon() const { return icon_; }
    Button *pointer() const { return pointer_; }

private:
    Button *icon_;
    Button *pointer_;
};

} // namespace controls
