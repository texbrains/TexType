// The program: TexType's windows and the service behind the add-ins (docs/EDITOR.md). Started again while it runs,
// it shows the running copy's main window and quits.
//   TexType                the program, its main window shown
//   TexType --background   the program in the tray only (the login entry)
//   TexType --test-door    with the test door open (the Office runs drive the add-ins' editor window through the pipe)
//   TexType --register     (Windows, the installer) registers the add-ins of this folder, the fonts and the login
//                          entry, and ends; a failure's reason goes to the standard output, the exit code is 1
//   TexType --unregister   (Windows, the uninstaller) removes them and the recognition models; the settings stay

#include "../src/language.h"
#include "../src/program/program.h"

#include <QApplication>
#include <QMessageBox>
#include <cstdio>
#include <app_ffi.h>

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    const QStringList arguments = QApplication::arguments();
#ifdef Q_OS_WIN
    const bool registering = arguments.contains(QStringLiteral("--register"));
    if (registering || arguments.contains(QStringLiteral("--unregister"))) {
        char *error = nullptr;
        const bool done = registering ? tt_install_register(&error) : tt_install_unregister(&error);
        if (error) std::fputs(error, stdout);
        tt_string_free(error);
        return done ? 0 : 1;
    }
#endif
    // the standard widgets that remain (the source text box, scroll bars) in Fusion, the same on every system
    QApplication::setStyle(QStringLiteral("Fusion"));
    QApplication::setApplicationDisplayName(QStringLiteral("TexType"));
    // the windows close to the tray; the program ends from the tray's menu
    QApplication::setQuitOnLastWindowClosed(false);
    language::install(app, tt_windows_chinese() ? language::Shown::Chinese : language::Shown::English);
    program::Program program;
    QString error;
    const bool testDoor = arguments.contains(QStringLiteral("--test-door"));
    switch (program.start(testDoor, &error)) {
    case program::Program::Started::Running: return 0;
    case program::Program::Started::Failed:
        QMessageBox::critical(nullptr, QApplication::applicationDisplayName(), error);
        return 1;
    case program::Program::Started::Yes: break;
    }
    if (!arguments.contains(QStringLiteral("--background"))) program.showMain();
    return QApplication::exec();
}
