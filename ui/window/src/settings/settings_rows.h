// The rows of the settings pages, one look for all: a section's heading, a setting's name with its choices beside it
// (word buttons, the chosen one between brackets) or its switches (word buttons, each on one hatched), a line of state
// text, a row of actions.
#pragma once

#include <QString>
#include <QWidget>
#include <functional>

class QLabel;
class QVBoxLayout;

namespace settings {

// A choice's word and its value in the settings file.
struct Choice {
    QString label;
    QString value;
};

// A page: its rows from the top, the rest empty.
QVBoxLayout *pageColumn(QWidget *page);
QLabel *heading(const QString &text);
// The setting's name and its choices; `chosen` gets the value of the one clicked, which becomes the chosen one.
QWidget *choiceRow(const QString &name, const QList<Choice> &choices, const QString &current,
                   std::function<void(const QString &)> chosen);
// A switch's word, whether it is on, and what to do when it is turned.
struct Switch {
    QString label;
    bool on;
    std::function<void(bool)> changed;
};
// The setting's name and its switches side by side, each on or off by itself (an on one hatched, as a toggle is).
QWidget *switchRow(const QString &name, const QList<Switch> &switches);
// The setting's name and a key (as Qt writes a key sequence): a click on the key waits for the next key pressed with a
// modifier (Escape keeps the old one); `chosen` gets it, and the row shows it once `chosen` answers true.
QWidget *keyRow(const QString &name, const QString &current, std::function<bool(const QString &)> chosen);
// A line of text (a state, a progress), in the muted colour when `muted`.
QLabel *stateLine(bool muted = false);
// Widgets side by side from the left.
QWidget *actionRow(const QList<QWidget *> &actions);

} // namespace settings
