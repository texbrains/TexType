// The test door (docs/EDITOR.md, layer 3): what the Office runs do in the add-ins' editor window, through the window's
// own paths (key events to the part with the focus, the buttons' clicks, the rows' paste), and the window's state read
// back. Served only when the program was started with --test-door.
#pragma once

#include <QByteArray>
#include <functional>

namespace editor {
class EditorWindow;
}

namespace program {

// Does `action` (core/protocol's EditorTest as JSON) in `window`; once the window has settled, `answer` gets its state
// (EditorState as JSON).
void testDoor(editor::EditorWindow &window, const QByteArray &action, std::function<void(const QByteArray &)> answer);

} // namespace program
