// The editor window an add-in opens for one formula (ui/editor/src/office/EditorWindow.tsx, EditorWorkspace.tsx):
// the formula rows in the centre and every control a module of the module layer: the size, undo and redo, Cancel and
// Insert (the window's own), the alignment, the formatting, the LaTeX source toggle and the symbol panel, each movable
// to any edge and removable (Insert and the layout button cannot be removed); the formula's right-click menu inserts a
// matrix. The LaTeX source opens where its button is: in the panel place of that edge (in place of the symbols when
// they are there, at their size), without the button on the symbols' edge, else at the bottom; Ctrl+\ moves the
// focus between the formula and the source, opening it when needed. While the source has the focus or an incomplete
// draft the rows are shown only; a draft that does not even preview shows in their place.
// Insert (Ctrl+S) answers with the rows' LaTeX and the size; closing with the title bar inserts a changed formula,
// else cancels; a refused insert shows the app's reason at the window's foot. The main window has Copy (Ctrl+S)
// instead: every row on the clipboard; and two modules more: recognition (recognition/recognition_module.h, also an
// image pasted into the formula) and the settings button.
#pragma once

#include "format_controls.h"
#include "../formula/formula_field.h"

#include <QJsonValue>
#include <QPointer>
#include <QWidget>
#include <functional>

namespace formula {
class FormulaRows;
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

    // What the window is for: an add-in's formula (Cancel and Insert), or the program's main window (Copy puts the
    // formula on the clipboard; closing it only hides it; recognition and the settings button).
    enum class Purpose { Insert, Copy };

    // `recognizer`: the main window's (Purpose::Copy) recognition.
    explicit EditorWindow(LayoutStore store, Purpose purpose = Purpose::Insert, recognition::Recognizer *recognizer = nullptr,
                          QWidget *parent = nullptr);
    ~EditorWindow() override;

    // A formula to edit (empty: a new one) at a size in points; Insert reads "Update" for a formula opened to edit.
    void open(const QString &latex, double fontSizePt);
    // The app refused the insert (its reason is worded for the user): the formula stays for the user to correct.
    void refuse(const QString &reason);

    formula::FormulaRows *rows() const { return rows_; }
    recognition::RecognitionModule *recognition() const { return recognition_; }
    source::SourceDock *sourceDock() const { return dock_; }
    // The message the window shows at its foot (empty: none).
    QString message() const;
    bool sourceOpen() const { return sourceOpen_; }
    void setSourceOpen(bool open);
    layout::ModuleLayout *modules() const { return modules_; }
    double fontSizePt() const { return fontSizePt_; }

    // FormatTarget
    TypingState &typing() override { return typing_; }
    bool hasSelection() override;
    void styleSelection(StyleKind kind, std::optional<QColor> colour) override;
    void typingChanged() override;

signals:
    void inserted(const QString &latex, double fontSizePt);
    void cancelled();
    // the settings button, or recognition without the models (`recognition`: open at its section)
    void settingsWanted(bool recognition);

protected:
    void closeEvent(QCloseEvent *event) override;
    void paintEvent(QPaintEvent *event) override;

private:
    void insert();
    void cancel();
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
    QLabel *draft_;
    source::SourceDock *dock_;
    bool sourceOpen_ = false;
    layout::ModuleLayout *modules_;
    formula::Letter letter_ = formula::Letter::ComputerModern;
    double fontSizePt_ = 12;
    Alignment alignment_ = Alignment::Left;
    TypingState typing_;
    int tab_ = 0;
    bool update_ = false;
    // what the formula was when opened (size and LaTeX), to tell whether the user changed it
    QString opened_;
    bool finishing_ = false;
    std::array<QPointer<QWidget>, 2> history_;
};

} // namespace editor
