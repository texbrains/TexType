// The roles: what each colour, pattern, line and size is for, over the palette (palette.h). Controls and windows
// read these only. The values follow today's editor (ui/editor/src/styles/tokens.css) until it is removed.
#pragma once

#include <QColor>
#include <QFont>

namespace theme {

// The colours by what they are for.
struct Roles {
    QColor window;    // behind everything in a window
    QColor surface;   // rows, boxes, the formula's paper
    QColor text;
    QColor textMuted;
    QColor line;      // hairlines between rows and around docks
    QColor mark;      // the chosen one's brackets, focus
    QColor pattern;   // the dot screen (hover), the hatch (on, pressed) and the box shadow: the ink, thin
    QColor primary;   // the primary action and a solid chosen one
    QColor onPrimary; // what stands on it
    QColor boxFrame;  // a floating box's frame
    QColor zone;      // where a dragged module would go
    // in a formula being edited
    QColor caret;
    QColor selection;      // behind what is selected
    QColor marker;         // an empty slot
    QColor markerCurrent;  // the empty slot the caret is in
    // the LaTeX source, in shades of the ink: commands and names in the ink itself, then these
    QColor codeSoft;   // numbers, strings
    QColor codeLight;  // operators, brackets
    QColor codeFaint;  // comments, the line numbers
};

// The roles of the one colour scheme.
const Roles &roles();

// The interface font, with the system's Chinese font for what it lacks, at a size in pixels.
QFont uiFont(QFont::Weight weight, qreal pixelSize);
// The code font (LaTeX shown as text).
QFont codeFont(QFont::Weight weight, qreal pixelSize);

// Sizes, in pixels at 100 %.
inline constexpr qreal TextSizeHeading = 16; // a settings page's heading
inline constexpr qreal TextSize = 13;
inline constexpr qreal TextSizeMedium = 12;  // messages, the LaTeX source's code, the completions' numbers
inline constexpr qreal TextSizeSmall = 11;
inline constexpr qreal TextSizeTiny = 10;    // a candidate's number, the matrix size under its grid
inline constexpr int ControlHeight = 30;
inline constexpr int IconButtonSize = 28;
inline constexpr qreal IconSize = 21;
inline constexpr qreal IconSizeSmall = 11;
inline constexpr qreal LogoHeight = 18;    // the LaTeX logo's height (it is wider than the square icons)
inline constexpr int PointerSize = 10;     // the narrow side of a pointer beside an icon
inline constexpr int RowHeight = 30;
inline constexpr qreal MarkWidth = 1.5;    // the chosen one's brackets: line width and arm length
inline constexpr qreal MarkArm = 5;
inline constexpr int BoxFrame = 1;         // a floating box: its frame, the heavier top rule, the hard shadow's offset
inline constexpr int BoxRule = 2;
inline constexpr int BoxShadowOffset = 3;
inline constexpr qreal BusyBar = 2;        // the primary action at work: the bar along its foot, how far it filled
inline constexpr qreal BusyFill = 0.92;
inline constexpr qreal DisabledOpacity = 0.45;
inline constexpr qreal DotCell = 4;        // the dot screen: one dot of this radius in the middle of every cell
inline constexpr qreal DotRadius = 0.95;
inline constexpr qreal HatchLine = 1;      // the hatch: lines rising to the right, this thick, this far apart
inline constexpr qreal HatchPeriod = 5;    // (measured across them)

} // namespace theme
