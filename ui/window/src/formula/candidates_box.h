// The candidates of a command being typed (docs/DECISIONS.md, 2026-12-09): side by side in a strip, each cell a label
// ("1.\frac": the number, when the number keys pick it, faint; the command muted) on the window's grey over its
// drawing on paper, as wide as the wider of the two, a hairline between cells. A drawing is drawn whole: smaller where
// it is taller than its band, a single character larger. The current one's label is ink, hanging from the box's top
// rule, with ink sides down to the box's foot; the cell under the pointer shows the dot screen over its drawing. More
// cells than fit scroll so the current one shows. A click picks one.
#pragma once

#include "../controls/floating_box.h"
#include "formula_field.h"

#include <QList>
#include <memory>
#include <vector>

struct TtView;

namespace formula {

class CandidatesBox : public controls::FloatingBox {
    Q_OBJECT

public:
    struct Cell {
        QString command;
        // what the cell draws; empty: the command draws nothing by itself
        QString preview;
        // on the page the number keys pick from (0: none)
        int number = 0;
        bool current = false;
    };

    explicit CandidatesBox(QWidget *parent);
    ~CandidatesBox() override;

    // The cells, their drawings in this letter font.
    void setCells(const QList<Cell> &cells, Letter letter);
    QSize sizeHint() const override;

signals:
    void picked(int index);

protected:
    void paintEvent(QPaintEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void leaveEvent(QEvent *event) override;

private:
    // The cell under a point of the box (-1: none).
    int cellAt(const QPoint &point) const;
    // The number a cell's label starts with ("1."; none: empty).
    static QString numberText(const Cell &cell);
    // A cell's drawing (null: the engine draws nothing).
    static TtView *drawingOf(const QString &preview, Letter letter);
    // The cells shown from first_ on: as many as fit.
    int visibleCount() const;
    // The width of the cells shown, their gaps included.
    int shownWidth() const;

    QList<Cell> cells_;
    struct ViewDeleter {
        void operator()(TtView *view) const;
    };
    std::vector<std::unique_ptr<TtView, ViewDeleter>> views_;
    // each cell's width
    std::vector<int> widths_;
    // the first cell shown
    int first_ = 0;
    int hovered_ = -1;
};

} // namespace formula
