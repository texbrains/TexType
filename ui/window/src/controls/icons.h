// The one icon family (TeXBrains sheet): solid ink on a 24-unit grid, bars and tools straight solid shapes with
// square ends. The SVG files in assets/icons hold the same paths as today's editor (ui/editor/src/controls/
// icons.tsx). Every icon a window shows is drawn here (tools/check-structure.mjs). A colour icon is two layers: the
// ink drawing and the bar tinted with the colour it applies.
// Generated outlines: the LaTeX logo from LM Roman (GUST Font License); B, I and the colour icons traced from the
// owner's drawings.
#pragma once

#include <QColor>
#include <QRectF>
#include <QSizeF>
#include <array>
#include <optional>

class QPainter;

namespace controls {

enum class Icon {
    Undo,            // the last edit taken back: a swoosh back to a pointer
    Redo,            // the edit put back: the undo swoosh mirrored
    AlignLeft,       // rows to the left: a pointer and bars ragged right
    AlignCenter,     // rows centred: bars on a middle line
    AlignRight,      // rows to the right: a pointer and bars ragged left
    Bold,            // a slanted heavy B between two speed bars
    Italic,          // a slanted I between two speed bars
    FontColor,       // the font colour: a flat-topped A over a bar in the colour it applies
    BackgroundColor, // the background colour: a paint roller over a framed bar filled with the colour it applies
    Sample,          // a colour sample in the colour menus: the A alone, in the colour it stands for
    Layout,          // the window as four solid regions
    Matrix,          // solid square brackets round four cells
    CaretDown,       // more, below: a pointer triangle
    CaretRight,      // more, beside: a pointer triangle
    Trash,           // removed: a solid bin, two slots cut out
    Reset,           // back to the default: a solid ring turning back to a pointer
    Plus,            // another colour: a solid plus
    Close,           // cancel: a solid cross
    Check,           // insert: a solid tick
    Latex,           // the LaTeX source: the LaTeX logo, set as TeX sets it
    Recognize,       // recognition: a scan frame of four solid corners round a scan bar
    Settings,        // the settings: three solid slider bars, each with its knob
};

inline constexpr std::array<Icon, 22> AllIcons = {
    Icon::Undo,   Icon::Redo,      Icon::AlignLeft,  Icon::AlignCenter, Icon::AlignRight, Icon::Bold,  Icon::Italic,
    Icon::FontColor, Icon::BackgroundColor, Icon::Sample, Icon::Layout, Icon::Matrix, Icon::CaretDown,
    Icon::CaretRight, Icon::Trash, Icon::Reset, Icon::Plus, Icon::Close, Icon::Check, Icon::Latex, Icon::Recognize,
    Icon::Settings,
};

// The size an icon is drawn at: the family's size or small (inside a narrow control).
QSizeF iconSize(Icon icon, bool small);

// Draws `icon` in `ink`, centred in `box`. `applies` is the colour a colour icon's bar shows (the font colour: the
// ink when none is chosen; the background: none) or the colour a sample stands for.
void paintIcon(QPainter &painter, const QRectF &box, Icon icon, const QColor &ink, bool small = false,
               std::optional<QColor> applies = std::nullopt);

} // namespace controls
