#include "settings_rows.h"

#include "../controls/button.h"
#include "../theme/roles.h"

#include <QBoxLayout>
#include <QLabel>

namespace settings {

using namespace theme;

namespace {

// a setting's name takes this width, its choices start after it
constexpr int NameWidth = 150;
constexpr int PageMargin = 24;

QLabel *label(const QString &text, QFont::Weight weight, qreal size, const QColor &colour)
{
    auto *l = new QLabel(text);
    l->setFont(uiFont(weight, size));
    QPalette palette = l->palette();
    palette.setColor(QPalette::WindowText, colour);
    l->setPalette(palette);
    return l;
}

} // namespace

QVBoxLayout *pageColumn(QWidget *page)
{
    auto *column = new QVBoxLayout(page);
    column->setContentsMargins(PageMargin, PageMargin - 6, PageMargin, PageMargin);
    column->setSpacing(10);
    column->setAlignment(Qt::AlignTop);
    return column;
}

QLabel *heading(const QString &text)
{
    QLabel *l = label(text, QFont::DemiBold, TextSize + 3, roles().text);
    l->setContentsMargins(0, 6, 0, 4);
    return l;
}

QWidget *choiceRow(const QString &name, const QList<Choice> &choices, const QString &current,
                   std::function<void(const QString &)> chosen)
{
    auto *row = new QWidget;
    row->setAccessibleName(name);
    auto *line = new QHBoxLayout(row);
    line->setContentsMargins(0, 0, 0, 0);
    line->setSpacing(4);
    QLabel *title = label(name, QFont::Normal, TextSize, roles().text);
    title->setFixedWidth(NameWidth);
    line->addWidget(title);
    QList<controls::Button *> buttons;
    for (const Choice &choice : choices) {
        auto *button = controls::Button::forTab(choice.label, row);
        button->setChosen(choice.value == current ? controls::Chosen::Brackets : controls::Chosen::No);
        buttons.append(button);
        line->addWidget(button);
    }
    line->addStretch();
    for (qsizetype k = 0; k < buttons.size(); ++k)
        QObject::connect(buttons[k], &QAbstractButton::clicked, row, [buttons, k, value = choices[k].value, chosen] {
            for (qsizetype j = 0; j < buttons.size(); ++j)
                buttons[j]->setChosen(j == k ? controls::Chosen::Brackets : controls::Chosen::No);
            chosen(value);
        });
    return row;
}

QLabel *stateLine(bool muted)
{
    QLabel *l = label(QString(), QFont::Normal, TextSize, muted ? roles().textMuted : roles().text);
    l->setWordWrap(true);
    l->setTextInteractionFlags(Qt::TextSelectableByMouse);
    return l;
}

QWidget *actionRow(const QList<QWidget *> &actions)
{
    auto *row = new QWidget;
    auto *line = new QHBoxLayout(row);
    line->setContentsMargins(0, 4, 0, 0);
    line->setSpacing(8);
    for (QWidget *action : actions) line->addWidget(action);
    line->addStretch();
    return row;
}

} // namespace settings
