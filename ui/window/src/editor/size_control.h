// The formula's size for Office (ui/editor/src/office/fontSizes.ts, EditorWindow's size): a muted word and the size
// over a hairline with a pointer; in a column only the size's short name (小二, 10.5). A click opens the sizes: the
// Chinese sizes Word lists first, then point sizes (the current one included).
#pragma once

#include <QWidget>
#include <functional>

namespace editor {

// A size Word accepts: 5 to 200 pt, in hundredths.
double wordFontSize(double pt);

QWidget *makeSizeControl(Qt::Orientation orientation, double pt, std::function<void(double)> choose);

} // namespace editor
