// The LaTeX source dock (LatexSourceEditor.tsx with EditorWorkspace.tsx's applySource): the source's text box, and
// above it, while the draft differs from the formula, a row with its state and a Reset button. Every edit goes to the
// rows as it is typed: a complete draft replaces them, an incomplete one previews (the rows shown only); a draft that
// does not even preview leaves the rows, and the window shows the draft in their place. A command name being typed is
// applied once its completions close. Leaving the box with a complete draft writes the formula's source back (in its
// own layout); with an incomplete one the draft stays. The formula changed elsewhere: the box follows, unless it has
// the focus or an incomplete draft.
#pragma once

#include "../formula/formula_rows.h"

#include <QWidget>

class QLabel;

namespace controls {
class Button;
}

namespace source {

class SourceEdit;

class SourceDock : public QWidget {
    Q_OBJECT

public:
    explicit SourceDock(formula::FormulaRows *rows, QWidget *parent = nullptr);

    SourceEdit *edit() const { return edit_; }
    bool focused() const { return focused_; }
    // why the draft is not complete (empty: it is)
    QString error() const { return error_; }
    // the draft previews in the rows (else, with an error, the window shows it in their place)
    bool previewing() const { return preview_; }
    QString draft() const;

    // The formula changed: the box follows unless it has the focus or an incomplete draft.
    void rowsChanged();
    // The formula's source written into the box whatever it holds (a step of the history replayed, the dock opened).
    void sync();
    // The draft applied again (after the rows were their own for a moment).
    void reapply();

signals:
    // The focus, the draft's state or the box's text changed: the window follows (rows shown only, the draft in their
    // place).
    void stateChanged();

private:
    void publish(const QString &text);
    void setText(const QString &text);
    void focusChanged(bool focused);
    void updateHeader();

    formula::FormulaRows *rows_;
    SourceEdit *edit_;
    QWidget *header_;
    QLabel *notice_;
    controls::Button *reset_;
    // the last draft the rows took (or previewed)
    QString accepted_;
    bool dirty_ = false;
    QString error_;
    bool preview_ = true;
    bool focused_ = false;
    // a command name is being typed: the draft waits until its completions close
    bool held_ = false;
};

} // namespace source
