#include "split_button.h"

#include "button.h"

#include <QBoxLayout>

namespace controls {

SplitButton::SplitButton(controls::Icon drawing, Qt::Orientation orientation, QWidget *parent) : QWidget(parent)
{
    const bool row = orientation == Qt::Horizontal;
    auto *box = new QBoxLayout(row ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom, this);
    box->setContentsMargins(0, 0, 0, 0);
    box->setSpacing(0);
    icon_ = Button::forIcon(drawing, this);
    pointer_ = Button::forPointer(!row, this);
    box->addWidget(icon_);
    box->addWidget(pointer_);
}

} // namespace controls
