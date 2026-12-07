// The rows of the settings pages, one look for all: a section's heading, a setting's name with its choices beside it
// (word buttons, the chosen one between brackets), a line of state text, a row of actions.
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
// A line of text (a state, a progress), in the muted colour when `muted`.
QLabel *stateLine(bool muted = false);
// Widgets side by side from the left.
QWidget *actionRow(const QList<QWidget *> &actions);

} // namespace settings
