#include "floating_box.h"

#include "../theme/roles.h"

#include <QPainter>
#include <QVBoxLayout>

namespace controls {

using namespace theme;

FloatingBox::FloatingBox(QWidget *parent) : QWidget(parent)
{
    // a floating window shows the parent's pixels in the shadow's corners
    setAttribute(Qt::WA_TranslucentBackground);
    auto *rows = new QVBoxLayout(this);
    rows->setContentsMargins(BoxFrame, BoxRule, BoxFrame + BoxShadowOffset, BoxFrame + BoxShadowOffset);
    rows->setSpacing(0);
}

void FloatingBox::paintEvent(QPaintEvent *)
{
    const Roles &r = roles();
    QPainter painter(this);
    const QRect box = rect().adjusted(0, 0, -BoxShadowOffset, -BoxShadowOffset);
    painter.fillRect(box.translated(BoxShadowOffset, BoxShadowOffset), r.pattern);
    painter.fillRect(box, r.boxFrame);
    painter.fillRect(box.adjusted(BoxFrame, BoxRule, -BoxFrame, -BoxFrame), r.surface);
}

} // namespace controls
