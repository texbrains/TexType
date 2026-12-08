// The one icon family (TeXBrains sheet): solid ink on a 24-unit grid, bars and tools straight solid shapes with
// square ends. The SVG files in assets/icons hold the same paths as today's editor (ui/editor/src/controls/
// icons.tsx). Every icon a window shows is drawn here (tools/check-structure.mjs). A colour icon is layers: the ink
// drawing and the part tinted with the colour it applies (the font colour's rule, the background's chip).
// Bold, italic and the two colours are type rather than icons, narrower than the square icons (18 by 24 units):
// Garamond letters (EB Garamond outlines, SIL Open Font License), a rule and a solid chip. Generated outlines: the
// LaTeX logo from LM Roman (GUST Font License).
#pragma once

#include <QColor>
#include <QRectF>
#include <QSizeF>
#include <array>
#include <optional>

class QPainter;

namespace controls {

enum class Icon {
    Undo,            // the last edit taken back: a band hooked back to a pointer, square corners
    Redo,            // the edit put back: the undo hook mirrored
    AlignLeft,       // rows to the left: a pointer and bars ragged right
    AlignCenter,     // rows centred: bars on a middle line
    AlignRight,      // rows to the right: a pointer and bars ragged left
    Bold,            // a Garamond bold B
    Italic,          // a Garamond italic I
    FontColor,       // the font colour: a Garamond A over a rule in the colour it applies
    BackgroundColor, // the background colour: the A on a solid chip in the colour it applies
    Sample,          // a font colour in its menu: the A alone, in the colour it stands for (a background: its chip)
    Layout,          // the window as four solid regions
    Matrix,          // solid square brackets round four cells
    CaretDown,       // more, below: a pointer triangle
    CaretRight,      // more, beside: a pointer triangle
    Trash,           // removed: a solid bin, two slots cut out
    Reset,           // back to the default: a solid ring turning back to a pointer
    Plus,            // another colour: a solid plus
    Close,           // cancel: a solid cross
    Check,           // done: a solid tick (the main window's Copy in a narrow column)
    InlineMark,      // a new formula inline: a solid block inside a line of text, lines above and below
    DisplayMark,     // a new formula displayed: a solid block on its own line, centred, lines above and below
    Insert,          // insert (or update) the formula: an arrow into the text caret, an I-beam
    Latex,           // the LaTeX source: the LaTeX logo, set as TeX sets it
    Recognize,       // recognition: a scan frame of four solid corners round a scan bar
    Settings,        // the settings: three solid slider bars, each with its knob
};

inline constexpr std::array<Icon, 25> AllIcons = {
    Icon::Undo,   Icon::Redo,      Icon::AlignLeft,  Icon::AlignCenter, Icon::AlignRight, Icon::Bold,  Icon::Italic,
    Icon::FontColor, Icon::BackgroundColor, Icon::Sample, Icon::Layout, Icon::Matrix, Icon::CaretDown,
    Icon::CaretRight, Icon::Trash, Icon::Reset, Icon::Plus, Icon::Close, Icon::Check, Icon::InlineMark,
    Icon::DisplayMark, Icon::Insert, Icon::Latex, Icon::Recognize, Icon::Settings,
};

// The size an icon is drawn at: the family's size or small (inside a narrow control); type is narrower.
QSizeF iconSize(Icon icon, bool small);

// Draws `icon` in `ink`, centred in `box`. `applies` is the colour a colour icon shows (the font colour's rule: the
// ink when none is chosen; the background's chip: a faint tint of the ink when none is chosen, and on a dark chip the
// A takes the paper's colour) or the colour a sample stands for.
void paintIcon(QPainter &painter, const QRectF &box, Icon icon, const QColor &ink, bool small = false,
               std::optional<QColor> applies = std::nullopt);

} // namespace controls
