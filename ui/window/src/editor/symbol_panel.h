// The symbol panel (ui/editor/src/toolbar): a tab per group, drawn as two symbols of it (its name the tooltip), and
// the open one's templates as a type case, cells ruled by hairlines, each drawn by the engine; a click inserts. A
// wider or taller panel shows more, never bigger: in a column (the side edges) the tabs keep their width, as many to a
// row as fit of 12, 6 or 4, and the templates fill rows as wide as the panel; in a row (the top and bottom edges) the
// tabs are one row and the templates fill as many rows as the panel's height holds, column by column, scrolling
// sideways.
#pragma once

#include "../formula/formula_field.h"
#include "../formula/picture.h"

#include <QWidget>
#include <functional>
#include <vector>

namespace editor {

// One tab's templates, painted: a card per template, one cell (a physics expression's two), packed with no gap: a
// wide card that does not fit the rest of a row waits for the next row and the next cards fill that rest.
class TemplateGrid : public QWidget {
    Q_OBJECT

public:
    TemplateGrid(Qt::Orientation orientation, formula::Letter letter, QWidget *parent = nullptr);

    void setTab(int tab);
    // For a row: how many rows the panel's height holds.
    void setRows(int rows);
    QSize sizeHint() const override;
    bool hasHeightForWidth() const override { return orientation_ == Qt::Vertical; }
    int heightForWidth(int width) const override;
    // A template's cell (for tests): its rectangle, by catalogue id.
    QRect cellOf(const QString &id) const;
    // How many templates the tab shown has.
    int count() const { return int(cells_.size()); }

signals:
    void picked(const QString &id);

protected:
    bool event(QEvent *event) override;
    void paintEvent(QPaintEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void leaveEvent(QEvent *event) override;
    void resizeEvent(QResizeEvent *event) override;

private:
    struct Cell {
        QString id;
        QString tip;
        bool wide;
        formula::Picture picture;
        QRect rect;
        bool cases;
    };
    // The cells placed for a width (a column) or for the rows (a row); returns the size they take.
    QSize place(int width);
    // The cells' rectangles for a width, worked out only.
    QSize arrange(int width, std::vector<QRect> &rects) const;
    // How many columns a card takes of a row of `columns`.
    static int span(const Cell &cell, int columns);
    int cellAt(QPoint point) const;

    Qt::Orientation orientation_;
    formula::Letter letter_;
    std::vector<Cell> cells_;
    int rows_ = 4;
    int hovered_ = -1;
    int pressed_ = -1;
};

class SymbolPanel : public QWidget {
    Q_OBJECT

public:
    // `tab`: the tab open (the window keeps it while the panel is made again); `setTab` keeps a new one.
    SymbolPanel(Qt::Orientation orientation, formula::Letter letter, int tab, std::function<void(int)> setTab,
                QWidget *parent = nullptr);
    TemplateGrid *grid() const { return grid_; }
    int tabCount() const;

signals:
    void picked(const QString &id);

protected:
    void paintEvent(QPaintEvent *event) override;
    void resizeEvent(QResizeEvent *event) override;

private:
    Qt::Orientation orientation_;
    TemplateGrid *grid_;
    QWidget *tabs_;
};

} // namespace editor
