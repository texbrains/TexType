// A formula being edited: the engine's drawing of it, the empty slots' markers, the selection and the caret (AxMath's
// L-shaped caret), all from core/editing through the app's C interface. Keys move the caret (arrows, Home/End, Tab;
// Shift selects) and type (characters, Backspace, Delete, Enter, Escape, Ctrl+Z/Ctrl+Y); an input method's text is
// typed when it is committed, its preedit shown at the caret until then. While a command is typed its candidates show
// in a box at the caret. The mouse places the caret, double and
// triple clicks select the item and the slot, a drag selects.
#pragma once

#include "formula_field.h"

#include <QElapsedTimer>
#include <QTimer>
#include <QWidget>
#include <memory>

struct TtEditor;

namespace formula {

class CandidatesBox;

class EditorField : public QWidget {
    Q_OBJECT

public:
    explicit EditorField(QWidget *parent = nullptr);
    ~EditorField() override;

    // A new formula (the caret at its end); on failure the field is empty and error() says why.
    void setLatex(const QString &latex);
    void setLetter(Letter letter);
    void setFontSize(double px);

    QString error() const { return error_; }
    // The formula's LaTeX now.
    QString latex() const;
    QSize sizeHint() const override;
    QVariant inputMethodQuery(Qt::InputMethodQuery query) const override;

protected:
    void paintEvent(QPaintEvent *event) override;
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
    // A widget point as px from the formula's reference point.
    QPointF formulaPoint(const QPointF &point) const;
    QPointF origin() const;
    void caretMoved();
    // After an edit: the formula's size may have changed.
    void edited();
    // The caret's box in the widget (for the input method's candidate window).
    QRectF caretRect() const;
    // The candidates of a command being typed: shown at the caret, or hidden.
    void updateCandidates();

    QString latex_;
    Letter letter_ = Letter::ComputerModern;
    double fontSize_ = 24;
    QString error_;
    struct EditorDeleter {
        void operator()(TtEditor *editor) const;
    };
    std::unique_ptr<TtEditor, EditorDeleter> editor_;
    QTimer blink_;
    bool caretOn_ = true;
    // a third click soon after a double click selects the slot
    QElapsedTimer sinceDouble_;
    // what the input method is composing, not typed yet
    QString preedit_;
    // on the field's window, made when first needed
    CandidatesBox *candidates_ = nullptr;
};

} // namespace formula
