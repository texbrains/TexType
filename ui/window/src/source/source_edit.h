// The LaTeX source's text box (LatexSourceEditor.tsx, latexSourceEditorSupport.ts, latexSourceCompletion.ts): Qt's
// text box with the source's look and keys. Ruled as the formula rows are: 24 px lines, a hairline under every line
// (a wrapped line is one row), the line numbers in an icon-wide column closed off by a hairline (the caret's in ink),
// indent guides; the code in shades of the ink (commands strongest, comments faintest); the bracket pair at the caret
// bold in a hairline frame, a bracket without its pair underlined with the error mark's wavy line. A command being
// typed shows its completions (Up/Down, a number of the page, Enter or Tab to put one in, Escape to close); one put in
// brings its fields, which Tab visits in turn. Enter after \begin{name} opens the environment; a new line is indented
// by structure, a line that closes something indented again as it is typed; Tab and Shift+Tab indent the lines.
// Copied source leaves as other programs read it (bold spelled portably).
//
// A QTextEdit rather than a QPlainTextEdit: the plain one ignores a fixed line height, which the ruled lines need.
#pragma once

#include "../formula/formula_field.h"
#include "source_completions.h"

#include <QTextCursor>
#include <QTextEdit>
#include <functional>

namespace source {

class SourceEdit : public QTextEdit {
    Q_OBJECT

public:
    // The completions of a command typed (with its backslash: `\fr`, `\begin{ma`), best first.
    using Complete = std::function<QList<SourceCompletions::Row>(const QString &typed)>;

    SourceEdit(Complete complete, QWidget *parent = nullptr);
    ~SourceEdit() override;

    // The text set from outside (the rows changed): no step of the box's own undo, the caret kept where it was as far
    // as the text goes.
    void setSource(const QString &text);
    // The letter font the completions draw in.
    void setLetter(formula::Letter letter) { letter_ = letter; }
    // A command name is being typed and its completions show.
    bool typingCommand() const;
    SourceCompletions *completions() const { return completions_; }

signals:
    // The user changed the text.
    void edited();
    // The completions closed (a draft held while a command was typed can go now).
    void completionsClosed();
    void focusChanged(bool focused);

protected:
    void keyPressEvent(QKeyEvent *event) override;
    void focusInEvent(QFocusEvent *event) override;
    void focusOutEvent(QFocusEvent *event) override;
    void resizeEvent(QResizeEvent *event) override;
    void paintEvent(QPaintEvent *event) override;
    QMimeData *createMimeDataFromSelection() const override;

private:
    friend class Gutter;

    // every line 24 px, the text's margins
    void setLook();
    // The command being typed before the caret: where it starts and its text (none: an empty text).
    std::pair<int, QString> commandBefore() const;
    void updateCompletions();
    void closeCompletions();
    void accept(int index);
    // The fields of what was put in: Tab goes to the next one (`from` the current one), past the last they end.
    bool nextField();
    void endFields();
    // Enter: an environment opened after \begin{name}, else a new line indented by structure.
    void newLine();
    // The line's leading spaces made what the structure above it asks for.
    void reindent(QTextCursor line);
    // Tab and Shift+Tab: the lines of the selection indented one step more or less.
    void indentLines(bool more);
    void matchBrackets();
    // The line numbers' column, and the rows the code stands in.
    void paintGutter(QPaintEvent *event);
    // where a block's first row starts in the box
    int topOf(const QTextBlock &block) const;

    Complete complete_;
    formula::Letter letter_ = formula::Letter::ComputerModern;
    QWidget *gutter_;
    SourceCompletions *completions_ = nullptr;
    QList<QTextCursor> fields_;
    int field_ = -1;
    // where the brackets at the caret are (-1: none); whether they pair
    int bracket_ = -1;
    int partner_ = -1;
    // how much lower the rows are drawn than Qt lays the lines out
    int shift_ = 0;
    // the text being set from outside, not by the user
    bool setting_ = false;
};

} // namespace source
