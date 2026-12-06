// The candidates of a command being typed (docs/DECISIONS.md, 2026-12-02): side by side in cells of one size, the number
// in the corner, the drawing in a fixed area, the command under it on up to two lines; the current one between
// brackets, its number and command in ink. More cells than fit scroll so the current one shows. A click picks one.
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
    int visibleCount() const;

    QList<Cell> cells_;
    struct ViewDeleter {
        void operator()(TtView *view) const;
    };
    std::vector<std::unique_ptr<TtView, ViewDeleter>> views_;
    // the first cell shown
    int first_ = 0;
    int hovered_ = -1;
};

} // namespace formula
