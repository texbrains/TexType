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

namespace editor {

using namespace theme;

namespace {

constexpr int Tabs = 9;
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
    if (orientation_ == Qt::Vertical) {
        const int columns = qMax(1, width / ColumnCellMin);
        const double cell = double(width) / columns;
        int column = 0, row = 0;
        for (Cell &c : cells_) {
            const int span = c.wide ? qMin(2, columns) : 1;
            if (column + span > columns) {
                column = 0;
                ++row;
            }
            c.rect = QRect(qRound(column * cell), row * ColumnCellHeight, qRound((column + span) * cell) - qRound(column * cell),
                           ColumnCellHeight);
            column += span;
        }
        const int rows = cells_.empty() ? 0 : row + 1;
        return {width, rows * ColumnCellHeight + 1};
    }
    // a row: rows of cells filled column by column, a wide cell taking two columns of its row
    QSet<QPair<int, int>> taken;
    int column = 0, row = 0, widest = 0;
    const auto advance = [&] {
        if (++row == rows_) {
            row = 0;
            ++column;
        }
    };
    for (Cell &c : cells_) {
        const int span = c.wide ? 2 : 1;
        while (taken.contains({column, row}) || (span == 2 && taken.contains({column + 1, row}))) advance();
        for (int k = 0; k < span; ++k) taken.insert({column + k, row});
        c.rect = QRect(column * RowCellWidth, row * RowCellHeight, span * RowCellWidth, RowCellHeight);
        widest = qMax(widest, column + span);
        advance();
    }
    return {widest * RowCellWidth + 1, rows_ * RowCellHeight + 1};
}

QSize TemplateGrid::sizeHint() const
{
    return const_cast<TemplateGrid *>(this)->place(orientation_ == Qt::Vertical ? qMax(width(), ColumnCellMin * 6) : 0);
}

int TemplateGrid::heightForWidth(int width) const
{
    return const_cast<TemplateGrid *>(this)->place(width).height();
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
    tabs_ = new QWidget;
    tabs_->setAccessibleName(Texts::formulaCategories());
    QList<controls::Button *> buttons;
    for (int i = 0; i < Tabs; ++i) {
        auto *button = controls::Button::forTab(Texts::tab(i), tabs_);
        button->setChosen(i == tab ? controls::Chosen::Brackets : controls::Chosen::No);
        buttons.append(button);
    }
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
        auto *grid = new QGridLayout(tabs_);
        grid->setContentsMargins(7, 6, 7, 7);
        grid->setHorizontalSpacing(4);
        grid->setVerticalSpacing(2);
        for (int i = 0; i < Tabs; ++i) {
            // each tab fills its third of the row
            buttons[i]->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
            grid->addWidget(buttons[i], i / 3, i % 3);
        }
        column->addWidget(tabs_);
        scroll->setWidgetResizable(true);
        scroll->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    } else {
        auto *row = new QHBoxLayout(tabs_);
        row->setContentsMargins(7, 4, 7, 4);
        row->setSpacing(4);
        for (controls::Button *button : buttons) {
            button->setMinimumWidth(72);
            row->addWidget(button);
        }
        row->addStretch();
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
