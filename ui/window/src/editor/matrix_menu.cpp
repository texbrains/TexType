#include "matrix_menu.h"

#include "../controls/icons.h"
#include "../controls/menu_item.h"
#include "../controls/shade.h"
#include "../formula/picture.h"
#include "../texts.h"
#include "../theme/roles.h"
#include "popup.h"

#include <QAbstractButton>
#include <QBoxLayout>
#include <QKeyEvent>
#include <QLabel>
#include <QMouseEvent>
#include <QPainter>
#include <QPointer>
#include <app_ffi.h>

namespace editor {

using namespace theme;

namespace {

constexpr int Borders = 6;
constexpr int GridSize = 5;
constexpr int Cell = 24;
// a border's picture: its base size, how far it grows, the share of the button it fills
constexpr double BorderBasePx = 14;
constexpr double BorderMaxScale = 1.15;
constexpr double BorderInset = 0.72;

// A border's button: its picture; the chosen one in solid ink (brackets would read as a border).
class BorderButton : public QAbstractButton {
public:
    BorderButton(int border, formula::Letter letter, QWidget *parent)
        : QAbstractButton(parent), picture_(QString::fromUtf8(tt_matrix_border_preview(size_t(border))), letter, BorderBasePx)
    {
        setFocusPolicy(Qt::NoFocus);
        setAttribute(Qt::WA_Hover);
        setCheckable(true);
        setFixedSize(IconButtonSize, IconButtonSize);
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        const Roles &r = roles();
        QPainter painter(this);
        painter.setRenderHint(QPainter::Antialiasing);
        if (isChecked()) painter.fillRect(rect(), r.primary);
        else if (isDown()) controls::paintShade(painter, rect(), controls::Shade::Hatch);
        else if (underMouse()) controls::paintShade(painter, rect(), controls::Shade::Dots);
        picture_.paint(painter, rect(), isChecked() ? r.onPrimary : r.text, BorderMaxScale, BorderInset);
    }

private:
    formula::Picture picture_;
};

// The rows × columns grid: the cells a matrix of the hovered size covers are hatched; a click picks the size.
class SizeGrid : public QWidget {
public:
    SizeGrid(QLabel *size, std::function<void(int, int)> pick, QWidget *parent)
        : QWidget(parent), size_(size), pick_(std::move(pick))
    {
        setMouseTracking(true);
        setFixedSize(GridSize * Cell + 1, GridSize * Cell + 1);
        setAccessibleName(Texts::matrixRowsAndColumns());
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        const Roles &r = roles();
        QPainter painter(this);
        for (int row = 0; row < GridSize; ++row)
            for (int column = 0; column < GridSize; ++column) {
                const QRect cell(1 + column * Cell, 1 + row * Cell, Cell - 1, Cell - 1);
                if (row < rows_ && column < columns_) controls::paintShade(painter, cell, controls::Shade::Hatch);
            }
        for (int k = 0; k <= GridSize; ++k) {
            painter.fillRect(QRect(k * Cell, 0, 1, height()), r.line);
            painter.fillRect(QRect(0, k * Cell, width(), 1), r.line);
        }
    }

    void mouseMoveEvent(QMouseEvent *event) override
    {
        const QPoint p = event->position().toPoint();
        const int rows = qBound(1, p.y() / Cell + 1, GridSize);
        const int columns = qBound(1, p.x() / Cell + 1, GridSize);
        if (rows == rows_ && columns == columns_) return;
        rows_ = rows;
        columns_ = columns;
        size_->setText(Texts::matrixSize(rows_, columns_));
        update();
    }

    void leaveEvent(QEvent *) override
    {
        rows_ = columns_ = 0;
        size_->clear();
        update();
    }

    void mouseReleaseEvent(QMouseEvent *event) override
    {
        if (event->button() == Qt::LeftButton && rows_ > 0) pick_(rows_, columns_);
    }

private:
    QLabel *size_;
    std::function<void(int, int)> pick_;
    int rows_ = 0;
    int columns_ = 0;
};

} // namespace

void openFormulaMenu(QWidget *rows, QPoint at, formula::Letter letter, std::function<void(int, int, int)> insert)
{
    auto *menu = new Popup(rows);
    menu->setAccessibleName(Texts::formula());
    auto *item = new controls::MenuItem(Texts::insertMatrix(), menu);
    item->setIcon(controls::Icon::Matrix);
    item->setOpens(true);
    item->setLast(true);
    menu->layout()->addWidget(item);
    menu->openAt(rows->mapTo(rows->window(), at));

    auto picker = std::make_shared<QPointer<Popup>>();
    const auto openPicker = [=] {
        if (*picker) return;
        auto *box = new Popup(item);
        box->setParentPopup(menu);
        box->setAccessibleName(Texts::matrix());
        auto *content = new QWidget(box);
        box->layout()->addWidget(content);
        auto *row = new QHBoxLayout(content);
        row->setContentsMargins(8, 8, 8, 8);
        row->setSpacing(10);
        auto *borders = new QVBoxLayout;
        borders->setSpacing(2);
        auto chosen = std::make_shared<int>(2);
        QList<BorderButton *> buttons;
        for (int b = 0; b < Borders; ++b) {
            auto *button = new BorderButton(b, letter, content);
            button->setChecked(b == *chosen);
            buttons.append(button);
            borders->addWidget(button);
        }
        for (int b = 0; b < Borders; ++b)
            QObject::connect(buttons[b], &QAbstractButton::clicked, content, [=] {
                *chosen = b;
                for (int k = 0; k < Borders; ++k) buttons[k]->setChecked(k == b);
            });
        borders->addStretch();
        row->addLayout(borders);
        auto *right = new QVBoxLayout;
        right->setSpacing(4);
        auto *size = new QLabel(content);
        size->setFont(uiFont(QFont::Normal, 10));
        size->setAlignment(Qt::AlignCenter);
        size->setFixedHeight(18);
        QPalette palette = size->palette();
        palette.setColor(QPalette::WindowText, roles().textMuted);
        size->setPalette(palette);
        auto *grid = new SizeGrid(size, [=](int r, int c) {
            insert(r, c, *chosen);
            menu->close();
        }, content);
        right->addWidget(grid);
        right->addWidget(size);
        row->addLayout(right);
        box->openBeside(menu);
        QObject::connect(menu, &Popup::closed, box, &QWidget::close);
        *picker = box;
        item->setOn(true);
    };
    QObject::connect(item, &QAbstractButton::clicked, menu, openPicker);
    // hover opens it too, and the right arrow
    struct Opener : QObject {
        std::function<void()> open;
        bool eventFilter(QObject *, QEvent *event) override
        {
            if (event->type() == QEvent::Enter || (event->type() == QEvent::KeyPress &&
                                                   static_cast<QKeyEvent *>(event)->key() == Qt::Key_Right))
                open();
            return false;
        }
    };
    auto *opener = new Opener;
    opener->setParent(menu);
    opener->open = openPicker;
    item->installEventFilter(opener);
    item->setFocus();
}

} // namespace editor
