#include "symbol_panel.h"

#include "../controls/button.h"
#include "../controls/shade.h"
#include "../language.h"
#include "../texts.h"
#include "../theme/roles.h"

#include <QBoxLayout>
#include <QGridLayout>
#include <QHelpEvent>
#include <QMouseEvent>
#include <QPainter>
#include <QScrollArea>
#include <QScrollBar>
#include <QSet>
#include <QToolTip>
#include <app_ffi.h>
#include <memory>

namespace editor {

using namespace theme;

namespace {

constexpr int Tabs = 12;
// each tab as the formula that stands for its group (its name is its tooltip), in the tabs' order
// (two symbols each, braced as ordinary symbols: no space of TeX's between them, so a pair reads as one)
const char *const TabSymbols[Tabs] = {
    "{\\frac{a}{b}}{x^2}",
    "{\\hat{\\square}}{\\sqrt{\\square}}",
    "{\\int}{\\sum}",
    "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}",
    "{\\leq}{\\approx}",
    "{\\pm}{\\times}",
    "{\\in}{\\forall}",
    "{\\angle}{\\triangle}",
    "{\\alpha}{\\beta}",
    "{\\rightarrow}{\\Rightarrow}",
    "{\\hbar}{|\\psi\\rangle}",
    "{\\mathbb{A}}{\\mathcal{B}}",
};
// a tab's size (TabStrip arranges them): lower than a control (ControlHeight), so the templates keep the room
constexpr int TabHeight = 30;
constexpr int TabMinWidth = 34;
// a tab's formula: its base size, how far it grows in the tab, how much of the tab it may fill
constexpr double TabSymbolPx = 15.95;
// (two thirds of the tab at most: the room round a pair is wider than the room inside it)
constexpr double TabSymbolMaxScale = 1.15;
constexpr double TabSymbolInset = 0.66;
// a template's cell: at least this wide in a column, this wide and tall in a row, this tall in a column
constexpr int ColumnCellMin = 38;
constexpr int RowCellWidth = 40;
constexpr int RowCellHeight = 30;
constexpr int ColumnCellHeight = 34;
// the type case's margin in the panel
constexpr int CaseMargin = 6;
// the pictures: their base size, how far they grow in a cell (a cases brace more, to stay legible)
constexpr double PictureBasePx = 15.95;
constexpr double PictureMaxScale = 1.25;
constexpr double PictureInset = 0.88;
constexpr double CasesMaxScale = 1.85;
constexpr double CasesInset = 0.98;

// The tabs: in a column, even rows (12, 6 or 4 to a row: as many as are each at least TabMinWidth wide) across the whole
// width, edge to edge with the templates under them, their symbols at one size whatever the width (decided
// 2026-12-07); in a row of the panel, one row at the least width, scrolling sideways.
class TabStrip : public QWidget {
public:
    explicit TabStrip(Qt::Orientation orientation) : orientation_(orientation)
    {
        QSizePolicy policy(QSizePolicy::Preferred, QSizePolicy::Fixed);
        policy.setHeightForWidth(orientation == Qt::Vertical);
        setSizePolicy(policy);
    }

    void setTabs(const QList<controls::Button *> &tabs)
    {
        tabs_ = tabs;
        for (controls::Button *tab : tabs_) {
            tab->setParent(this);
            tab->setFixedHeight(TabHeight);
        }
        place();
    }

    // How many tabs stand in a row at a width.
    int perRow(int width) const
    {
        if (orientation_ == Qt::Horizontal) return int(tabs_.size());
        for (const int n : {12, 6, 4})
            if ((width - 2 * CaseMargin) / n >= TabMinWidth) return n;
        return 4;
    }

    QSize sizeHint() const override
    {
        const int n = orientation_ == Qt::Horizontal ? int(tabs_.size()) : 6;
        const int width = 2 * CaseMargin + n * TabMinWidth;
        return {width, heightForWidth(width)};
    }
    bool hasHeightForWidth() const override { return orientation_ == Qt::Vertical; }
    int heightForWidth(int width) const override
    {
        const int n = perRow(width);
        const int rows = (int(tabs_.size()) + n - 1) / n;
        return 2 * MarginY + rows * TabHeight;
    }

protected:
    void resizeEvent(QResizeEvent *) override { place(); }

private:
    static constexpr int MarginY = 4;

    void place()
    {
        // the strip as tall as its rows: a layout may not ask its height for its width
        if (orientation_ == Qt::Vertical) {
            const int h = heightForWidth(width());
            if (height() != h) setFixedHeight(h);
        }
        const int n = perRow(width());
        // a column: the rows' width shared out among their tabs; a row of the panel: the least width each
        const double tab = orientation_ == Qt::Vertical ? double(width() - 2 * CaseMargin) / n : TabMinWidth;
        for (int i = 0; i < int(tabs_.size()); ++i) {
            const int row = i / n, column = i % n;
            const int left = CaseMargin + qRound(column * tab);
            tabs_[i]->setGeometry(left, MarginY + row * TabHeight, CaseMargin + qRound((column + 1) * tab) - left, TabHeight);
        }
    }

    Qt::Orientation orientation_;
    QList<controls::Button *> tabs_;
};

} // namespace

TemplateGrid::TemplateGrid(Qt::Orientation orientation, formula::Letter letter, QWidget *parent)
    : QWidget(parent), orientation_(orientation), letter_(letter)
{
    setMouseTracking(true);
    setAccessibleName(Texts::formulaTemplates());
    QSizePolicy policy = sizePolicy();
    policy.setHeightForWidth(orientation == Qt::Vertical);
    setSizePolicy(policy);
}

void TemplateGrid::setTab(int tab)
{
    cells_.clear();
    size_t count = 0;
    const TtTemplate *list = tt_toolbar_templates(size_t(tab), &count);
    const bool chinese = language::shown() == language::Shown::Chinese;
    for (size_t i = 0; i < count; ++i) {
        const QString id = QString::fromUtf8(list[i].id);
        const QString name = QString::fromUtf8(chinese ? list[i].name : list[i].name_en);
        cells_.push_back({id, name + QStringLiteral(" · ") + QString::fromUtf8(list[i].command), list[i].wide,
                          formula::Picture(QString::fromUtf8(list[i].preview), letter_, PictureBasePx), {},
                          id == QStringLiteral("cases") || id == QStringLiteral("cases-three")});
    }
    hovered_ = pressed_ = -1;
    resize(place(width()));
    updateGeometry();
    update();
}

void TemplateGrid::setRows(int rows)
{
    rows_ = qMax(1, rows);
    resize(place(width()));
    updateGeometry();
}

QSize TemplateGrid::place(int width)
{
    std::vector<QRect> rects;
    const QSize size = arrange(width, rects);
    for (size_t i = 0; i < cells_.size(); ++i) cells_[i].rect = rects[i];
    return size;
}

QSize TemplateGrid::arrange(int width, std::vector<QRect> &rects) const
{
    rects.assign(cells_.size(), QRect());
    if (orientation_ == Qt::Vertical) {
        const int columns = qMax(1, width / ColumnCellMin);
        const double cell = double(width) / columns;
        // rows filled left to right: each place takes the first card left that fits the rest of its row
        std::vector<bool> placed(cells_.size(), false);
        size_t left = cells_.size();
        int column = 0, row = 0;
        while (left > 0) {
            size_t pick = cells_.size();
            for (size_t i = 0; i < cells_.size() && pick == cells_.size(); ++i)
                if (!placed[i] && column + span(cells_[i], columns) <= columns) pick = i;
            if (pick == cells_.size()) {
                // nothing left fits the rest of the row (a wide card at its last cell, no single one left)
                column = 0;
                ++row;
                continue;
            }
            const int s = span(cells_[pick], columns);
            rects[pick] = QRect(qRound(column * cell), row * ColumnCellHeight, qRound((column + s) * cell) - qRound(column * cell),
                                ColumnCellHeight);
            placed[pick] = true;
            --left;
            column += s;
            if (column == columns) {
                column = 0;
                ++row;
            }
        }
        const int rows = cells_.empty() ? 0 : row + (column > 0 ? 1 : 0);
        return {width, rows * ColumnCellHeight + 1};
    }
    // a row: rows of cells filled column by column, each free place taking the first card left that fits it (a wide
    // one takes the place beside it too)
    QSet<QPair<int, int>> taken;
    std::vector<bool> placed(cells_.size(), false);
    size_t left = cells_.size();
    int widest = 0;
    for (int column = 0; left > 0; ++column)
        for (int row = 0; row < rows_ && left > 0; ++row) {
            if (taken.contains({column, row})) continue;
            for (size_t i = 0; i < cells_.size(); ++i) {
                if (placed[i]) continue;
                const int s = cells_[i].wide ? 2 : 1;
                if (s == 2 && taken.contains({column + 1, row})) continue;
                for (int k = 0; k < s; ++k) taken.insert({column + k, row});
                rects[i] = QRect(column * RowCellWidth, row * RowCellHeight, s * RowCellWidth, RowCellHeight);
                widest = qMax(widest, column + s);
                placed[i] = true;
                --left;
                break;
            }
        }
    return {widest * RowCellWidth + 1, rows_ * RowCellHeight + 1};
}

int TemplateGrid::span(const Cell &cell, int columns)
{
    return cell.wide ? qMin(2, columns) : 1;
}

// The sizes a layout asks for widths it tries (a scroll area: with its scroll bar and without) are worked out only: the
// cards are placed for the width the grid gets (resizeEvent).
QSize TemplateGrid::sizeHint() const
{
    std::vector<QRect> rects;
    return arrange(orientation_ == Qt::Vertical ? qMax(width(), ColumnCellMin * 6) : 0, rects);
}

int TemplateGrid::heightForWidth(int width) const
{
    std::vector<QRect> rects;
    return arrange(width, rects).height();
}

void TemplateGrid::resizeEvent(QResizeEvent *)
{
    place(width());
}

QRect TemplateGrid::cellOf(const QString &id) const
{
    for (const Cell &c : cells_)
        if (c.id == id) return c.rect;
    return {};
}

int TemplateGrid::cellAt(QPoint point) const
{
    for (size_t i = 0; i < cells_.size(); ++i)
        if (cells_[i].rect.contains(point)) return int(i);
    return -1;
}

void TemplateGrid::paintEvent(QPaintEvent *)
{
    const Roles &r = roles();
    QPainter painter(this);
    painter.setRenderHint(QPainter::Antialiasing);
    for (size_t i = 0; i < cells_.size(); ++i) {
        const Cell &c = cells_[i];
        const QRect box = c.rect.adjusted(1, 1, 0, 0);
        if (int(i) == pressed_) controls::paintShade(painter, box, controls::Shade::Hatch);
        else if (int(i) == hovered_) controls::paintShade(painter, box, controls::Shade::Dots);
        c.picture.paint(painter, QRectF(box).adjusted(2, 2, -2, -2), r.text, c.cases ? CasesMaxScale : PictureMaxScale,
                        c.cases ? CasesInset : PictureInset);
        // the type case's rules: each cell's right and bottom, the case's top and left
        painter.fillRect(QRect(c.rect.right() + 1, c.rect.top(), 1, c.rect.height() + 1), r.line);
        painter.fillRect(QRect(c.rect.left(), c.rect.bottom() + 1, c.rect.width() + 1, 1), r.line);
        if (c.rect.top() == 0) painter.fillRect(QRect(c.rect.left(), 0, c.rect.width() + 1, 1), r.line);
        if (c.rect.left() == 0) painter.fillRect(QRect(0, c.rect.top(), 1, c.rect.height() + 1), r.line);
    }
}

bool TemplateGrid::event(QEvent *event)
{
    if (event->type() == QEvent::ToolTip) {
        auto *help = static_cast<QHelpEvent *>(event);
        const int i = cellAt(help->pos());
        if (i >= 0) QToolTip::showText(help->globalPos(), cells_[size_t(i)].tip, this, cells_[size_t(i)].rect);
        else QToolTip::hideText();
        return true;
    }
    return QWidget::event(event);
}

void TemplateGrid::mouseMoveEvent(QMouseEvent *event)
{
    const int i = cellAt(event->position().toPoint());
    if (i != hovered_) {
        hovered_ = i;
        update();
    }
}

void TemplateGrid::mousePressEvent(QMouseEvent *event)
{
    if (event->button() != Qt::LeftButton) return;
    pressed_ = cellAt(event->position().toPoint());
    update();
}

void TemplateGrid::mouseReleaseEvent(QMouseEvent *event)
{
    const int i = cellAt(event->position().toPoint());
    const bool click = i >= 0 && i == pressed_;
    pressed_ = -1;
    update();
    if (click) emit picked(cells_[size_t(i)].id);
}

void TemplateGrid::leaveEvent(QEvent *)
{
    hovered_ = -1;
    update();
}

SymbolPanel::SymbolPanel(Qt::Orientation orientation, formula::Letter letter, int tab, std::function<void(int)> setTab,
                         QWidget *parent)
    : QWidget(parent), orientation_(orientation)
{
    setAccessibleName(Texts::symbolsAndTemplates());
    // the scroll areas' viewports fill with the panel's paper
    QPalette paper = palette();
    paper.setColor(QPalette::Window, roles().surface);
    setPalette(paper);
    auto *column = new QVBoxLayout(this);
    column->setContentsMargins(0, 0, 0, 0);
    column->setSpacing(0);

    // the tabs: three a row in a column; one row that scrolls sideways in a row
    auto *strip = new TabStrip(orientation);
    tabs_ = strip;
    tabs_->setAccessibleName(Texts::formulaCategories());
    QList<controls::Button *> buttons;
    for (int i = 0; i < Tabs; ++i) {
        auto *button = controls::Button::forTab(Texts::tab(i), tabs_);
        auto symbol = std::make_shared<formula::Picture>(QString::fromLatin1(TabSymbols[i]), letter, TabSymbolPx);
        button->setPicture([symbol](QPainter &painter, const QRectF &box, const QColor &ink) {
            painter.setRenderHint(QPainter::Antialiasing);
            // fitted to the least tab, centred: one size at every width
            QRectF least(0, 0, TabMinWidth, TabHeight);
            least.moveCenter(box.center());
            symbol->paint(painter, least, ink, TabSymbolMaxScale, TabSymbolInset);
        });
        button->setChosen(i == tab ? controls::Chosen::Brackets : controls::Chosen::No);
        buttons.append(button);
    }
    strip->setTabs(buttons);
    grid_ = new TemplateGrid(orientation, letter);
    grid_->setTab(tab);
    for (int i = 0; i < Tabs; ++i) {
        // a press opens the tab: no wait for the click
        connect(buttons[i], &QAbstractButton::pressed, this, [this, buttons, i, setTab] {
            for (int j = 0; j < Tabs; ++j) buttons[j]->setChosen(i == j ? controls::Chosen::Brackets : controls::Chosen::No);
            setTab(i);
            grid_->setTab(i);
        });
    }
    connect(grid_, &TemplateGrid::picked, this, &SymbolPanel::picked);

    auto *scroll = new QScrollArea;
    scroll->setFrameShape(QFrame::NoFrame);
    scroll->setWidget(grid_);

    if (orientation == Qt::Vertical) {
        column->addWidget(tabs_);
        scroll->setWidgetResizable(true);
        scroll->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    } else {
        auto *tabScroll = new QScrollArea;
        tabScroll->setFrameShape(QFrame::NoFrame);
        tabScroll->setWidget(tabs_);
        tabScroll->setWidgetResizable(true);
        tabScroll->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        tabScroll->setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        tabScroll->setFixedHeight(tabs_->sizeHint().height());
        column->addWidget(tabScroll);
        scroll->setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    }
    auto *margin = new QWidget;
    auto *marginBox = new QVBoxLayout(margin);
    marginBox->setContentsMargins(CaseMargin, CaseMargin, CaseMargin, CaseMargin);
    marginBox->addWidget(scroll);
    column->addWidget(margin, 1);
}

void SymbolPanel::resizeEvent(QResizeEvent *event)
{
    QWidget::resizeEvent(event);
    if (orientation_ == Qt::Horizontal) {
        // as many rows as the templates' area holds
        const int area = height() - tabs_->sizeHint().height() - 2 * CaseMargin - 1;
        grid_->setRows(area / RowCellHeight);
    }
}

void SymbolPanel::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.fillRect(rect(), roles().surface);
    // the hairline under the tabs
    const int y = orientation_ == Qt::Vertical ? tabs_->geometry().bottom() + 1 : tabs_->parentWidget()->geometry().bottom() + 1;
    painter.fillRect(QRect(0, y, width(), 1), roles().line);
}

int SymbolPanel::tabCount() const
{
    return int(tabs_->findChildren<QAbstractButton *>().size());
}

} // namespace editor
