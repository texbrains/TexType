#include "size_control.h"

#include "../controls/icons.h"
#include "../controls/menu_item.h"
#include "../controls/shade.h"
#include "../texts.h"
#include "../theme/roles.h"
#include "popup.h"

#include <QAbstractButton>
#include <QLabel>
#include <QPainter>
#include <QScrollArea>
#include <QVBoxLayout>
#include <array>
#include <cmath>

namespace editor {

using namespace theme;

namespace {

// the Chinese sizes' points, in the order of Texts::chineseSize
constexpr std::array<double, 16> ChinesePoints = {42, 36, 26, 24, 22, 18, 16, 15, 14, 12, 10.5, 9, 7.5, 6.5, 5.5, 5};
// the sizes list's height at most
constexpr int ListHeight = 320;

int chineseIndex(double pt)
{
    for (int i = 0; i < int(ChinesePoints.size()); ++i)
        if (ChinesePoints[size_t(i)] == pt) return i;
    return -1;
}

// The point sizes to list (the Chinese ones are listed first), the current one included.
QList<double> pointSizes(double current)
{
    QList<double> sizes;
    for (int i = 0; i < 63; ++i) sizes.append(5 + i * 0.5);
    for (int i = 0; i < 18; ++i) sizes.append(38 + i * 2);
    for (double pt : {80, 90, 96, 100, 120, 144, 160, 180, 200}) sizes.append(pt);
    sizes.removeIf([](double pt) { return chineseIndex(pt) >= 0; });
    if (chineseIndex(current) < 0 && !sizes.contains(current)) {
        sizes.append(current);
        std::sort(sizes.begin(), sizes.end());
    }
    return sizes;
}

// The size, painted: the word and the value over a hairline with a pointer; in a column the short name.
class SizeButton : public QAbstractButton {
public:
    SizeButton(Qt::Orientation orientation, double pt) : orientation_(orientation), pt_(pt)
    {
        setFocusPolicy(Qt::NoFocus);
        setAttribute(Qt::WA_Hover);
        setCursor(Qt::PointingHandCursor);
        setToolTip(Texts::formulaFontSize());
        setAccessibleName(Texts::formulaFontSize());
    }

    QSize sizeHint() const override
    {
        if (orientation_ == Qt::Vertical) return {IconButtonSize, IconButtonSize};
        const QFontMetrics metrics(uiFont(QFont::Normal, TextSizeSmall));
        return {metrics.horizontalAdvance(Texts::size()) + metrics.horizontalAdvance(value()) + 8 + 8 + 8 + 11, ControlHeight};
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        const Roles &r = roles();
        QPainter painter(this);
        if (underMouse() || isDown()) controls::paintShade(painter, rect(), isDown() ? controls::Shade::Hatch : controls::Shade::Dots);
        if (orientation_ == Qt::Vertical) {
            const int i = chineseIndex(pt_);
            painter.setFont(uiFont(QFont::DemiBold, 10));
            painter.setPen(r.text);
            painter.drawText(rect(), Qt::AlignCenter, i >= 0 ? Texts::chineseSize(i) : QString::number(pt_));
            return;
        }
        painter.fillRect(QRect(0, height() - 1, width(), 1), r.line);
        painter.setFont(uiFont(QFont::Normal, TextSizeSmall));
        const QFontMetrics metrics(painter.font());
        int x = 4;
        painter.setPen(r.textMuted);
        painter.drawText(QRect(x, 0, width(), height()), Qt::AlignVCenter | Qt::AlignLeft, Texts::size());
        x += metrics.horizontalAdvance(Texts::size()) + 8;
        painter.setPen(r.text);
        painter.drawText(QRect(x, 0, width(), height()), Qt::AlignVCenter | Qt::AlignLeft, value());
        x += metrics.horizontalAdvance(value()) + 8;
        controls::paintIcon(painter, QRectF(x, 0, IconSizeSmall, height()), controls::Icon::CaretDown, r.text, true);
    }

private:
    QString value() const
    {
        const int i = chineseIndex(pt_);
        return i >= 0 ? Texts::sizeAndPoints(Texts::chineseSize(i), pt_) : Texts::points(pt_);
    }

    Qt::Orientation orientation_;
    double pt_;
};

// A muted heading in the sizes list.
QLabel *heading(const QString &text, QWidget *parent)
{
    auto *label = new QLabel(text, parent);
    label->setFont(uiFont(QFont::DemiBold, TextSizeSmall));
    label->setContentsMargins(10, 6, 10, 2);
    QPalette palette = label->palette();
    palette.setColor(QPalette::WindowText, roles().textMuted);
    label->setPalette(palette);
    return label;
}

} // namespace

double wordFontSize(double pt)
{
    return std::round(qBound(5.0, pt, 200.0) * 100) / 100;
}

QWidget *makeSizeControl(Qt::Orientation orientation, double pt, std::function<void(double)> choose)
{
    auto *button = new SizeButton(orientation, pt);
    QObject::connect(button, &QAbstractButton::clicked, button, [button, orientation, pt, choose] {
        auto *popup = new Popup(button);
        popup->setAccessibleName(Texts::formulaFontSize());
        auto *scroll = new QScrollArea(popup);
        scroll->setFrameShape(QFrame::NoFrame);
        scroll->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        auto *list = new QWidget;
        auto *column = new QVBoxLayout(list);
        column->setContentsMargins(0, 0, 0, 0);
        column->setSpacing(0);
        QList<controls::MenuItem *> items;
        controls::MenuItem *current = nullptr;
        const auto add = [&](const QString &label, double value) {
            auto *item = new controls::MenuItem(label, list);
            item->setOn(value == pt);
            if (value == pt) current = item;
            QObject::connect(item, &QAbstractButton::clicked, popup, [popup, choose, value] {
                popup->close();
                choose(wordFontSize(value));
            });
            column->addWidget(item);
            items.append(item);
        };
        column->addWidget(heading(Texts::chineseSizes(), list));
        for (int i = 0; i < int(ChinesePoints.size()); ++i)
            add(Texts::sizeAndPoints(Texts::chineseSize(i), ChinesePoints[size_t(i)]), ChinesePoints[size_t(i)]);
        column->addWidget(heading(Texts::pointSizes(), list));
        for (double value : pointSizes(pt)) add(Texts::points(value), value);
        items.last()->setLast(true);
        scroll->setWidget(list);
        scroll->setFixedSize(list->sizeHint().width() + 14, qMin(ListHeight, list->sizeHint().height()));
        popup->layout()->addWidget(scroll);
        popup->openNear(orientation == Qt::Vertical);
        // the current size in view
        if (current) scroll->ensureWidgetVisible(current);
    });
    return button;
}

} // namespace editor
