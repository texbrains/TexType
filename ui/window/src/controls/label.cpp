#include "label.h"

#include "../theme/roles.h"

#include <QLabel>

namespace controls {

QLabel *label(const QString &text, QFont::Weight weight, qreal pixelSize, const QColor &colour, QWidget *parent)
{
    auto *l = new QLabel(text, parent);
    l->setFont(theme::uiFont(weight, pixelSize));
    QPalette palette = l->palette();
    palette.setColor(QPalette::WindowText, colour);
    l->setPalette(palette);
    return l;
}

} // namespace controls
