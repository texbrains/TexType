// The editor window an add-in opens for one formula (ui/editor/src/office/EditorWindow.tsx, EditorWorkspace.tsx):
// the formula rows in the centre and every control a module of the module layer: the size, undo and redo, Cancel and
// Insert (the window's own), the alignment, the formatting, the LaTeX source toggle and the symbol panel, each movable
// to any edge and removable (Insert and the layout button cannot be removed); the formula's right-click menu inserts a
// matrix. The LaTeX source opens where its button is: in the panel place of that edge (in place of the symbols when
// they are there, at their size), without the button on the symbols' edge, else at the bottom; Ctrl+\ moves the
// focus between the formula and the source, opening it when needed. While the source has the focus or an incomplete
// draft the rows are shown only; a draft that does not even preview shows in their place.
// Insert (Ctrl+S) answers with the rows' LaTeX and the size; closing with the title bar inserts a changed formula,
// else cancels. A refused insert shows the app's reason at the window's foot.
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
namespace controls {
class FloatingBox;
}
namespace source {
class SourceDock;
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

    explicit EditorWindow(LayoutStore store, QWidget *parent = nullptr);
    ~EditorWindow() override;

    // A formula to edit (empty: a new one) at a size in points; Insert reads "Update" for a formula opened to edit.
    void open(const QString &latex, double fontSizePt);
    // The app refused the insert (its reason is worded for the user): the formula stays for the user to correct.
    void refuse(const QString &reason);

    formula::FormulaRows *rows() const { return rows_; }
    source::SourceDock *sourceDock() const { return dock_; }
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
    QPointer<controls::FloatingBox> message_;
    std::array<QPointer<QWidget>, 2> history_;
};

} // namespace editor
