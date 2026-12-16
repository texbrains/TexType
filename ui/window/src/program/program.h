// The program (docs/EDITOR.md): the app started behind it (the add-ins' pipe and their requests on the app's own
// threads), one copy per user (started again, it shows the running copy's main window and quits), an icon in the
// tray (a click or "Open TexType" shows the main window, "Quit" ends the program), the main window (the editor with
// Copy, recognition and the settings button, the settings shown in its formula's place; a change there reaches the
// panel at once), and the formula panel the add-ins share: hidden
// until an add-in opens it, then owned by the host window it works for, placed under that window's caret when it
// appears (while it shows, it stays there, also when it is opened again; opened for another window, it goes under
// that one's caret). Its shortcut (the settings' panelShortcut) is registered with Windows only while the user types in
// a host window whose add-in waits for the panel, or the panel is in front, so other programs keep the key: in the
// host it opens the panel, in the panel it goes back to the host window, as Esc and a written insert do.
#pragma once

#include <QObject>
#include <QPointer>

class QSystemTrayIcon;
class QWindow;
struct TtPanelView;

namespace editor {
class EditorWindow;
}
namespace recognition {
class Recognizer;
}
namespace settings {
class SettingsView;
}

namespace program {

class Program : public QObject {
    Q_OBJECT

public:
    enum class Started { Yes, Running, Failed };

    Program();
    ~Program() override;

    // Starts the app (`testDoor`: with the test door open, for the Office runs); `error` gets the reason when it could
    // not start.
    Started start(bool testDoor, QString *error);
    void showMain();
    // The settings in the main window, at their recognition section or where they were.
    void showSettings(bool recognition);
    // The settings file read again into what follows it at once: how typing behaves, in both windows.
    void applySettings();

    editor::EditorWindow *panel() const { return panel_; }
    editor::EditorWindow *mainWindow() const { return main_; }

    // The window in front or the window typed in changed, or the hosts did: the shortcut is registered while the user
    // types in a host window.
    void followForeground();
    // The shortcut was pressed: in a host window it opens the panel, in the panel it goes back to the host window.
    void summon();
    // The window the panel works for gets the focus back (Esc, a written insert, the shortcut in the panel).
    void focusOwner();

private:
    // A copy of the app's panel view, kept past the call.
    struct View {
        unsigned long long window;
        // the caret's line (physical pixels); not known: the host gives none
        bool caretKnown;
        int left, top, right, bottom;
        int place;
        QString text;
        int mark;
        bool focus;
        // the host numbers display formulas
        bool numbering;
    };
    // what the app asks for (from its threads, moved to this one)
    void showPanel(const View &view);
    // the panel under the caret's line (above it near the screen's foot; under the window's middle when the caret's
    // place is not known), inside the screen's work area
    void placePanel(const View &view);
    // the shown panel out of the way of the caret's line: moved under it (above it near the screen's foot), keeping
    // its left edge, only when the line is under the panel
    void stepAside(const View &view);
    bool panelInFront() const;

    recognition::Recognizer *recognizer_;
    editor::EditorWindow *panel_;
    // the host window the panel is owned by (a foreign window Qt holds for it)
    QPointer<QWindow> owner_;
    unsigned long long ownerHandle_ = 0;
    bool hotkey_ = false;
    editor::EditorWindow *main_;
    // owned by the main window
    settings::SettingsView *settings_;
    QSystemTrayIcon *tray_;
};

} // namespace program
