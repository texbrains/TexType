// The program (docs/EDITOR.md): the app started behind it (the add-ins' pipe and their requests on the app's own
// threads), one copy per user (started again, it shows the running copy's main window and quits), an icon in the
// tray (a click or "Open TexType" shows the main window, "Quit" ends the program), the main window (the editor with
// Copy, recognition and the settings button), the settings window, and the add-ins' editor window, hidden until an
// add-in opens a formula in it.
#pragma once

#include <QObject>
#include <QPointer>

class QSystemTrayIcon;

namespace editor {
class EditorWindow;
}
namespace recognition {
class Recognizer;
}
namespace settings {
class SettingsWindow;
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
    // The settings window, at its recognition section or where it was.
    void showSettings(bool recognition);

    editor::EditorWindow *addins() const { return addins_; }
    editor::EditorWindow *mainWindow() const { return main_; }

private:
    // what the app asks for (from its threads, moved to this one)
    void open(const QString &latex, double fontSizePt);
    void front();
    void refuse(const QString &message);
    void hide();

    recognition::Recognizer *recognizer_;
    editor::EditorWindow *addins_;
    editor::EditorWindow *main_;
    settings::SettingsWindow *settings_;
    QSystemTrayIcon *tray_;
};

} // namespace program
