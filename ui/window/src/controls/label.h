// Words on a window: the interface font at a size of the roles, in a colour of the roles (a setting's name, a muted
// line, a size read out under the matrix grid).
#pragma once

#include <QFont>

class QColor;
class QLabel;
class QString;
class QWidget;

namespace controls {

QLabel *label(const QString &text, QFont::Weight weight, qreal pixelSize, const QColor &colour, QWidget *parent = nullptr);

} // namespace controls
