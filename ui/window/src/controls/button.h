// Every button of the windows. A window picks a kind and a state; how each looks is this file's alone: square, no
// frame; hover shows the dot screen, on and pressed the hatch, the chosen one of a group stands between brackets
// (or solid, where brackets would read as the content), disabled fades.
#pragma once

#include "icons.h"
#include "shade.h"

#include <QAbstractButton>
#include <functional>
#include <optional>

class QPainter;

namespace controls {

// The chosen one of a group.
enum class Chosen {
    No,
    Brackets, // between brackets: a tab, an alignment
    Solid,    // in solid ink, for a group whose own content is brackets or bars (the matrix borders)
};

class Button : public QAbstractButton {
    Q_OBJECT

public:
    enum class Kind {
        Icon,          // an icon
        Pointer,       // the narrow arrow beside an icon that opens its choices, beside it in a row
        PointerColumn, // the same under an icon, in a column
        Text,          // a word: a tab
        Secondary,     // an action in words
        Primary,       // the window's main action, solid
    };

    static Button *forIcon(controls::Icon drawing, QWidget *parent = nullptr);
    // An icon button whose drawing is a picture: `paint` draws it in the box, in the ink the button's state gives
    // (the matrix borders).
    static Button *forPicture(std::function<void(QPainter &, const QRectF &, const QColor &)> paint,
                              QWidget *parent = nullptr);
    static Button *forPointer(bool column, QWidget *parent = nullptr);
    static Button *forTab(const QString &label, QWidget *parent = nullptr);
    static Button *forSecondary(const QString &label, QWidget *parent = nullptr);
    static Button *forPrimary(const QString &label, QWidget *parent = nullptr);

    // A secondary or primary action in a narrow column: an icon instead of its words, square. The words stay as
    // its tooltip. An icon button made compact draws its icon at the column's width (the LaTeX logo).
    void setCompact(controls::Icon drawing);
    // A tab drawn as a picture instead of its words (a formula): `paint` draws it in the box, in the ink the tab's state
    // gives. The words stay as its tooltip and name.
    void setPicture(std::function<void(QPainter &, const QRectF &, const QColor &)> paint);
    // The colour a colour icon applies (its bar), or the colour a sample stands for.
    void setApplying(std::optional<QColor> colour);
    // A toggle that is on (hatched).
    void setActive(bool active);
    void setChosen(Chosen chosen);
    // A primary action at work: its bar fills.
    void setBusy(bool busy);
    void setShown(Shown shown);

    QSize sizeHint() const override;

protected:
    void paintEvent(QPaintEvent *event) override;

private:
    Button(Kind kind, QWidget *parent);
    Shade shade(bool hovered, bool pressed) const;

    Kind kind_;
    std::optional<controls::Icon> drawing_;
    std::optional<QColor> applies_;
    std::function<void(QPainter &, const QRectF &, const QColor &)> picture_;
    bool compact_ = false;
    bool active_ = false;
    Chosen chosen_ = Chosen::No;
    bool busy_ = false;
    Shown shown_ = Shown::Live;
};

} // namespace controls
