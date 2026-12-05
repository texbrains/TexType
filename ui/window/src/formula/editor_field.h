// A formula being edited (docs/EDITOR.md step 2: moving and selecting; typing follows): the engine's drawing of it,
// the empty slots' markers, the selection and the caret (AxMath's L-shaped caret), all from core/editing through the
// app's C interface. Keys move the caret (arrows, Home/End, Tab; Shift selects); the mouse places it, double and
// triple clicks select the item and the slot, a drag selects.
#pragma once

#include "formula_field.h"

#include <QElapsedTimer>
#include <QTimer>
#include <QWidget>
#include <memory>

struct TtEditor;

namespace formula {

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
    QSize sizeHint() const override;

protected:
    void paintEvent(QPaintEvent *event) override;
    void keyPressEvent(QKeyEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void mouseDoubleClickEvent(QMouseEvent *event) override;
    void focusInEvent(QFocusEvent *event) override;
    void focusOutEvent(QFocusEvent *event) override;
    bool focusNextPrevChild(bool next) override;

private:
    void rebuild();
    // A widget point as px from the formula's reference point.
    QPointF formulaPoint(const QPointF &point) const;
    QPointF origin() const;
    void caretMoved();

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
};

} // namespace formula
