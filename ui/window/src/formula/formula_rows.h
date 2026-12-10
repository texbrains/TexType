// The formula rows being edited (docs/EDITOR.md step 5): each row's drawing over a hairline, the empty slots' markers,
// the selection (across rows too) and the caret (AxMath's L-shaped caret), all from core/editing's rows through the
// app's C interface, which also places the rows. Keys move and type (Enter splits a row, or inserts where the window
// says so and then Shift+Enter does; Backspace at a row's start
// joins it, Up/Down go to the next row, Ctrl+A selects every row, Ctrl+Z/Ctrl+Y undo across rows); an input method's
// text is typed when it is committed, its preedit shown at the caret until then; a command being typed shows its
// candidates at the caret. The mouse places the caret, double and triple clicks select the item and the slot, a drag
// selects (across rows once it reaches another row), a press on a selection drags it (Ctrl at the release copies);
// near the edges of the scroll area around the rows a drag scrolls it, and the caret is kept in view there. Copy, cut
// and paste carry LaTeX, text for other programs, MathML and rows.
#pragma once

#include "formula_field.h"

#include <QColor>
#include <QElapsedTimer>
#include <QStringList>
#include <QTimer>
#include <QWidget>
#include <array>
#include <memory>
#include <optional>
#include <vector>

struct TtRows;
struct TtRowFrame;
struct TtCopied;

namespace formula {

class CandidatesBox;

// How the rows place their formulas.
enum class RowsAlignment { Left, Center, Right };
// A style button on the selection.
enum class SelectionStyle { Bold, Italic, Color, Background };
// How typing behaves (the user's input settings; these are their defaults): a word confirmed with Space becomes its
// command, units and function names go upright, and which structures the caret leaves by itself once typed in.
struct InputSwitches {
    bool escapes = true;
    bool upright = true;
    bool exitSuperscript = false;
    bool exitSubscript = false;
    bool exitAccent = true;
    bool exitFontCommand = true;
    bool operator==(const InputSwitches &) const = default;
};

class FormulaRows : public QWidget {
    Q_OBJECT

public:
    explicit FormulaRows(QWidget *parent = nullptr);
    ~FormulaRows() override;

    // A new formula in one row (the caret at its end); on failure there are no rows and error() says why.
    void setLatex(const QString &latex);
    void setLetter(Letter letter);
    // The formulas' size: 54 px times the zoom.
    void setZoom(double zoom);

    void setAlignment(RowsAlignment alignment);
    void setInput(const InputSwitches &input);
    InputSwitches input() const { return input_; }
    // Enter inserts (the panel): it asks for the insert, Shift+Enter starts a new line (Enter's own work elsewhere),
    // and while a command is typed Enter still puts its candidate in.
    void setEnterInserts(bool inserts) { enterInserts_ = inserts; }

    // A catalogue template inserted at the selection (a symbol panel button); a matrix of that size and border (the
    // right-click menu's picker). False when nothing changed.
    bool insertTemplate(const QString &id);
    bool insertMatrix(int rows, int columns, int border);
    // A style on the selection (none: the colour removed); false when nothing changed.
    bool styleSelection(SelectionStyle style, std::optional<QColor> colour);
    // The style for what is typed next.
    void setTypingStyle(bool bold, bool italic, std::optional<QColor> colour, std::optional<QColor> background);
    bool hasSelection() const;
    // Every row on the clipboard, whatever is selected (the main window's Copy).
    void copyAll();
    // Text pasted at the selection as a paste of plain text (the test door; the clipboard is not used).
    void pasteText(const QString &text);
    // Recognised rows put in at the selection (one row: its LaTeX at the caret), as a paste of rows is.
    void insertRows(const QStringList &rows);
    // Back one step (`redo`: forward one); whether there is one.
    bool undo(bool redo);
    bool canUndo(bool redo) const;

    // The LaTeX source dock: the rows as source (the rows' own while they preview), a draft of it applied (complete:
    // the rows are the draft's; incomplete: the rows preview it; not even that: the rows stay), the preview ended, the
    // completions of a command typed in the source (label, text with its fields, drawing; three strings each).
    enum class Draft { Applied, Preview, Unclosed };
    QString source() const;
    std::pair<Draft, QString> applySource(const QString &text);
    void endPreview();
    bool previewing() const;
    QList<std::array<QString, 3>> sourceCompletions(const QString &typed) const;
    // Shown only (while the source has the focus or a draft): keys and the mouse do nothing; a press asks for the
    // rows back (previewActivated).
    void setPreviewOnly(bool previewOnly);

    QString error() const { return error_; }
    // The rows' LaTeX as one formula (several rows in aligned).
    QString latex() const;
    int rowCount() const;
    QSize sizeHint() const override;
    QVariant inputMethodQuery(Qt::InputMethodQuery query) const override;

signals:
    // An image pasted (its recognised LaTeX goes in where the caret was).
    void imagePasted(const QImage &image);
    // The rows changed (an edit, a move): the window's controls follow.
    void changed();
    // A right-click at a point of the rows.
    void menuRequested(QPoint at);
    // A press on the rows while they are shown only.
    void previewActivated();
    // Enter, where it inserts.
    void insertWanted();

protected:
    void paintEvent(QPaintEvent *event) override;
    void resizeEvent(QResizeEvent *event) override;
    void keyPressEvent(QKeyEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void mouseDoubleClickEvent(QMouseEvent *event) override;
    void focusInEvent(QFocusEvent *event) override;
    void focusOutEvent(QFocusEvent *event) override;
    void inputMethodEvent(QInputMethodEvent *event) override;
    bool focusNextPrevChild(bool next) override;

private:
    void rebuild();
    void applyInput();
    // The rows' frames again (after an edit or a resize); the widget as tall as the rows.
    void relayout();
    void caretMoved();
    // After an edit: the rows' sizes may have changed.
    void edited();
    // The caret's box in the widget (for the input method's candidate window and the candidates).
    QRectF caretRect() const;
    // A row's formula reference point in the widget.
    QPointF origin(size_t row) const;
    void updateCandidates();
    void copy(bool cut);
    void toClipboard(const TtCopied &copied);
    void paste();
    // Whether a widget point is in the part of the rows the scroll area shows.
    bool visible(const QPointF &point) const;
    // A drag near the scroll area's edges scrolls it (AxMath's counters).
    void scrollTick();

    QString latex_;
    Letter letter_ = Letter::ComputerModern;
    double zoom_ = 0.6;
    QString error_;
    struct RowsDeleter {
        void operator()(TtRows *rows) const;
    };
    std::unique_ptr<TtRows, RowsDeleter> rows_;
    std::vector<TtRowFrame> frames_;
    double height_ = 0;
    QTimer blink_;
    bool caretOn_ = true;
    // a third click soon after a double click selects the slot
    QElapsedTimer sinceDouble_;
    // a press on a selection held this long starts its drag (MFC's drag delay)
    QTimer hold_;
    QPointF pressed_;
    // while the button is held: the last pointer position and the edge-scrolling counters
    QTimer scroll_;
    QPointF pointer_;
    int scrollCountX_ = 0;
    int scrollCountY_ = 0;
    // what the input method is composing, not typed yet
    QString preedit_;
    // on the rows' window, made when first needed
    CandidatesBox *candidates_ = nullptr;
    bool previewOnly_ = false;
    InputSwitches input_;
    bool enterInserts_ = false;
};

} // namespace formula
