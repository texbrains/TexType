// The formula panel the add-ins share, and the main window (ui/editor/src/office/EditorWindow.tsx, EditorWorkspace.tsx):
// the formula rows in the centre and every control a module of the module layer: undo and redo, the actions (the
// window's own), the alignment, the formatting, the LaTeX source toggle and the symbol panel, each movable to any edge
// and removable (the actions and the layout button cannot be removed); the formula's right-click menu inserts a matrix.
// The LaTeX source opens where its button is: in the panel place of that edge (in place of the symbols when they are
// there, at their size), without the button on the symbols' edge, else at the bottom; Ctrl+\ moves the focus between
// the formula and the source, opening it when needed. While the source has the focus or an incomplete draft the rows
// are shown only; a draft that does not even preview shows in their place.
// The panel (decided 2026-12-07): it shows what the caret of the document it works for is at.
// In text it holds the user's own formula, inserted inline or display as the switch beside Insert says (set by the
// add-in from the caret), a display one numbered when the toggle right of the LaTeX button is on (decided 2026-12-07;
// only for a host that numbers formulas: Word, WPS Writer, decided 2026-12-09);
// on an equation it shows that equation to edit (Insert is named Update, neither control shows), and the user's own
// formula comes back when the caret leaves it. Enter inserts, Shift+Enter starts a new line (decided 2026-12-08; in the
// LaTeX source Enter starts a line and Ctrl+Enter inserts), a written new formula empties the panel; Esc goes back to
// the document, the close button closes the panel, a press on its empty places moves it; a refused insert
// shows the add-in's reason at the panel's foot. The switch, Insert and undo / redo are pictures, their names and
// shortcuts the tooltips (decided 2026-12-08).
// The main window has Copy (Ctrl+S) instead: every row on the clipboard, and the settings button, which shows the
// settings in the formula's place (settings/settings_view.h; decided 2026-12-08: no window of their own). Both have
// recognition (recognition/recognition_module.h, also an image pasted into the formula; the panel's since 2026-12-07).
#pragma once

#include "format_controls.h"
#include "../formula/formula_field.h"

#include <QJsonValue>
#include <QPointer>
#include <QWidget>
#include <functional>

namespace formula {
class FormulaRows;
struct InputSwitches;
}
namespace layout {
class ModuleLayout;
}
namespace source {
class SourceDock;
}
namespace recognition {
class Recognizer;
class RecognitionModule;
}
class QStackedWidget;
class QLabel;

namespace editor {

class EditorWindow : public QWidget, public FormatTarget {
    Q_OBJECT

public:
    // Where the window's layout is kept (the settings file, through the app): read once, written on change (null:
    // the default layout).
    struct LayoutStore {
        std::function<QJsonValue()> read;
        std::function<void(const QJsonValue &)> write;
    };

    // What the window is for: the add-ins' formula panel (the mark, Insert, close), or the program's main window (Copy
    // puts the formula on the clipboard; closing it only hides it; the settings button).
    enum class Purpose { Panel, Copy };
    // The shape a new formula is inserted in.
    enum class Mark { Inline, Display, Numbered };
    Q_ENUM(Mark)

    // `recognizer`: the program's recognition (the main window always has it; a panel without it has no recognition).
    explicit EditorWindow(LayoutStore store, Purpose purpose = Purpose::Panel, recognition::Recognizer *recognizer = nullptr,
                          QWidget *parent = nullptr);
    ~EditorWindow() override;

    // The formula shown, as the user's own (the main window starts empty).
    void open(const QString &latex);
    // The panel: the caret is in text (the user's own formula, inserted as `mark`), on an equation (shown to edit), or
    // on an equation that cannot be read (why, with nothing to update).
    void showNew(Mark mark);
    void showEquation(const QString &latex);
    void showUnreadable(const QString &reason);
    // The last insert was written: a new formula empties, an edited one stays.
    void written();
    // Whether the host the panel works for numbers display formulas (the numbered toggle shows only then).
    void setNumbering(bool numbering);
    // The add-in refused the insert (its reason is worded for the user): the formula stays for the user to correct.
    void refuse(const QString &reason);
    Mark mark() const { return mark_; }
    // The panel shows an equation of the document to edit.
    bool editing() const { return update_; }
    // An insert is being written (the add-in has not answered).
    bool writing() const { return finishing_; }
    // Esc: back to the document (an open box closes first).
    void leave();

    formula::FormulaRows *rows() const { return rows_; }
    recognition::RecognitionModule *recognition() const { return recognition_; }
    source::SourceDock *sourceDock() const { return dock_; }
    // The message the window shows at its foot (empty: none).
    QString message() const;
    bool sourceOpen() const { return sourceOpen_; }
    void setSourceOpen(bool open);
    layout::ModuleLayout *modules() const { return modules_; }
    // How typing behaves (the user's input settings).
    void setInput(const formula::InputSwitches &input);
    // The main window: its settings view, shown in the formula's place or not.
    void setSettingsView(QWidget *view);
    void showSettings(bool shown);
    bool settingsShown() const;

    // FormatTarget
    TypingState &typing() override { return typing_; }
    bool hasSelection() override;
    void styleSelection(StyleKind kind, std::optional<QColor> colour) override;
    void typingChanged() override;

signals:
    // Insert (the main window: Copy needs no signal); `mark` is the shape for a new formula
    void inserted(const QString &latex, editor::EditorWindow::Mark mark);
    // Esc: back to the document
    void left();
    // the close button (or the system's close)
    void closed();
    // the settings button, or recognition without the models (`recognition`: open at its section)
    void settingsWanted(bool recognition);

protected:
    void closeEvent(QCloseEvent *event) override;
    void paintEvent(QPaintEvent *event) override;
    // the panel has no title bar: a press on its empty places (the strips between the controls, its frame) moves it
    void mousePressEvent(QMouseEvent *event) override;
    bool nativeEvent(const QByteArray &eventType, void *message, qintptr *result) override;

private:
    void insert();
    void showMessage(const QString &text);
    void refreshHistory();
    // the source's place (its button's edge), and the rows following its state
    void placeSource();
    void followSource();
    void toggleSourceFocus();
    // the rows' own LaTeX (not a draft's preview)
    QString ownLatex();

    Purpose purpose_;
    recognition::RecognitionModule *recognition_ = nullptr;
    formula::FormulaRows *rows_;
    QStackedWidget *centre_;
    // the window's face: the modules round the formula, or (the main window) its settings
    QStackedWidget *face_;
    QLabel *draft_;
    source::SourceDock *dock_;
    bool sourceOpen_ = false;
    layout::ModuleLayout *modules_;
    formula::Letter letter_ = formula::Letter::ComputerModern;
    Alignment alignment_ = Alignment::Left;
    TypingState typing_;
    int tab_ = 0;
    bool update_ = false;
    // the caret's equation cannot be read: nothing to update
    bool unreadable_ = false;
    Mark mark_ = Mark::Inline;
    bool numbering_ = true;
    // the user's own formula while the panel shows an equation of the document
    QString kept_;
    // an insert is being written: no second one until the add-in answers
    bool finishing_ = false;
    std::array<QPointer<QWidget>, 2> history_;
};

} // namespace editor
