// The formula's right-click menu (ui/editor/src/workspace/FormulaContextMenu.tsx, MatrixBuilder.tsx): "Insert
// matrix", whose picker opens beside the menu on hover, click or the right arrow: the borders in a column (the chosen
// one in solid ink), a rows × columns grid of 5 × 5 beside them, the size under the grid; a click on a cell inserts a
// matrix of that size with that border at the caret.
#pragma once

#include "../formula/formula_field.h"

#include <QPoint>
#include <functional>

class QWidget;

namespace editor {

// Opens the menu at a point of `rows`; `insert(rows, columns, border)` puts the matrix in (border as
// tt_matrix_border_preview numbers them).
void openFormulaMenu(QWidget *rows, QPoint at, formula::Letter letter, std::function<void(int, int, int)> insert);

} // namespace editor
