#include "settings_rows.h"

#include "../controls/button.h"
#include "../controls/label.h"
#include "../texts.h"
#include "../theme/roles.h"

#include <QBoxLayout>
#include <QKeyEvent>
#include <QKeySequence>
#include <QLabel>

namespace settings {

using namespace theme;

namespace {

// a setting's name takes this width, its choices start after it
constexpr int NameWidth = 150;
constexpr int PageMargin = 24;

using controls::label;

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
    QLabel *l = label(text, QFont::DemiBold, TextSizeHeading, roles().text);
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

QWidget *switchRow(const QString &name, const QList<Switch> &switches)
{
    auto *row = new QWidget;
    row->setAccessibleName(name);
    auto *line = new QHBoxLayout(row);
    line->setContentsMargins(0, 0, 0, 0);
    line->setSpacing(4);
    QLabel *title = label(name, QFont::Normal, TextSize, roles().text);
    title->setFixedWidth(NameWidth);
    line->addWidget(title);
    for (const Switch &each : switches) {
        // a word toggle, as the panel's numbering toggle is: hatched while on
        auto *button = controls::Button::forSecondary(each.label, row);
        button->setAccessibleName(each.label);
        button->setCheckable(true);
        button->setChecked(each.on);
        button->setActive(each.on);
        QObject::connect(button, &QAbstractButton::toggled, row, [button, changed = each.changed](bool on) {
            button->setActive(on);
            changed(on);
        });
        line->addWidget(button);
    }
    line->addStretch();
    return row;
}

QWidget *keyRow(const QString &name, const QString &current, std::function<bool(const QString &)> chosen)
{
    auto *row = new QWidget;
    row->setAccessibleName(name);
    auto *line = new QHBoxLayout(row);
    line->setContentsMargins(0, 0, 0, 0);
    line->setSpacing(4);
    QLabel *title = label(name, QFont::Normal, TextSize, roles().text);
    title->setFixedWidth(NameWidth);
    line->addWidget(title);
    const QString shown = QKeySequence::fromString(current, QKeySequence::PortableText).toString(QKeySequence::NativeText);
    auto *key = controls::Button::forSecondary(shown, row);
    key->setAccessibleName(name);
    line->addWidget(key);
    line->addStretch();
    // while it waits, the key's own presses decide
    struct Waiting : QObject {
        controls::Button *key;
        QString kept;
        std::function<bool(const QString &)> chosen;
        bool eventFilter(QObject *, QEvent *event) override
        {
            if (event->type() == QEvent::FocusOut) return end(kept), false;
            if (event->type() != QEvent::KeyPress) return false;
            const auto *press = static_cast<QKeyEvent *>(event);
            const int k = press->key();
            if (k == Qt::Key_Escape) return end(kept), true;
            if (k == Qt::Key_Control || k == Qt::Key_Shift || k == Qt::Key_Alt || k == Qt::Key_Meta) return true;
            const QKeySequence sequence(QKeyCombination(press->modifiers(), Qt::Key(k)));
            if (press->modifiers() & (Qt::ControlModifier | Qt::AltModifier | Qt::ShiftModifier | Qt::MetaModifier)
                && chosen(sequence.toString(QKeySequence::PortableText)))
                kept = sequence.toString(QKeySequence::NativeText);
            end(kept);
            return true;
        }
        void end(const QString &text)
        {
            key->removeEventFilter(this);
            key->setText(text);
            key->setChosen(controls::Chosen::No);
            key->clearFocus();
        }
    };
    auto *waiting = new Waiting;
    waiting->setParent(key);
    waiting->key = key;
    waiting->kept = shown;
    waiting->chosen = std::move(chosen);
    QObject::connect(key, &QAbstractButton::clicked, key, [key, waiting] {
        key->setText(Texts::pressAKey());
        key->setChosen(controls::Chosen::Brackets);
        key->setFocusPolicy(Qt::StrongFocus);
        key->installEventFilter(waiting);
        key->setFocus(Qt::MouseFocusReason);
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
