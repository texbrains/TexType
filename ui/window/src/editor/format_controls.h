// The formatting modules (ui/editor/src/workspace/FormulaFormattingControls.tsx): the rows' alignment (three buttons,
// the chosen one between brackets), and bold, italic, background and text colour. Bold and italic act on the
// selection; Ctrl+click turns the mode on or off for what is typed next, a click with nothing selected ends it. Each
// colour is a split button: its icon applies the colour it shows (on the selection, else on or off for what is typed
// next), the pointer beside it opens the colours: Automatic, nine samples five a row, any other colour.
#pragma once

#include <QColor>
#include <QWidget>
#include <functional>
#include <optional>

namespace editor {

enum class Alignment { Left, Center, Right };

// The style of what is typed next: bold and italic modes, and the colours the colour buttons apply (each on for
// what is typed next while its flag is).
struct TypingState {
    bool bold = false;
    bool italic = false;
    QColor color;
    bool colorOn = false;
    QColor background;
    bool backgroundOn = false;
};

enum class StyleKind { Bold, Italic, Color, Background };

// What the formatting modules act on (the editor window).
class FormatTarget {
public:
    virtual ~FormatTarget() = default;
    virtual TypingState &typing() = 0;
    virtual bool hasSelection() = 0;
    // A style on the selection; a colour (none: Automatic, no colour of its own) for the two colours.
    virtual void styleSelection(StyleKind kind, std::optional<QColor> colour) = 0;
    // The typing state changed (the formula takes it; the modules show it).
    virtual void typingChanged() = 0;
};

QWidget *makeAlignmentControls(Qt::Orientation orientation, Alignment current, std::function<void(Alignment)> choose);
QWidget *makeFormatControls(Qt::Orientation orientation, FormatTarget *target);

} // namespace editor
