// The completions of a command typed in the LaTeX source (latexSourceCompletion.ts): a list in the floating box, a
// row each (its number, the command with the letters matching what was typed underlined in bold, its drawing at the
// right), the rows paged by nine as the formula's candidates
// are, the page holding the current row numbered 1 to 9; the current row hatched. At most eight rows show; the list
// scrolls so the current one shows. A click picks a row.
#pragma once

#include "../controls/floating_box.h"
#include "../formula/formula_field.h"

#include <QList>
#include <QRectF>
#include <memory>
#include <vector>

class QPainter;
struct TtView;

namespace source {

class SourceCompletions : public controls::FloatingBox {
    Q_OBJECT

public:
    struct Row {
        QString label;
        // what it puts in: each field between U+0001 and U+0002
        QString text;
        QString preview;
    };

    explicit SourceCompletions(QWidget *parent);
    ~SourceCompletions() override;

    // The rows for what was typed (with its backslash).
    void setRows(const QList<Row> &rows, const QString &typed, formula::Letter letter);
    const QList<Row> &rows() const { return rows_; }
    int current() const { return current_; }
    void setCurrent(int index);
    // The row a number key picks on the current page (-1: none).
    int numbered(int number) const;
    QSize sizeHint() const override;

    static constexpr int PageSize = 9;

signals:
    void picked(int index);

protected:
    void paintEvent(QPaintEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void leaveEvent(QEvent *event) override;
    void wheelEvent(QWheelEvent *event) override;

private:
    int rowAt(const QPoint &point) const;
    void paintLabel(QPainter &painter, const QRectF &box, const QString &label) const;
    int shownCount() const;

    QList<Row> rows_;
    QString typed_;
    struct ViewDeleter {
        void operator()(TtView *view) const;
    };
    std::vector<std::unique_ptr<TtView, ViewDeleter>> views_;
    int current_ = 0;
    int first_ = 0;
    int hovered_ = -1;
};

} // namespace source
