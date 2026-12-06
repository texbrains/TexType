// The program: TexType's windows and the service behind the add-ins (docs/EDITOR.md). Started again while it runs,
// it shows the running copy's main window and quits.
//   TexType                the program, its main window shown
//   TexType --test-door    with the test door open (the Office runs drive the add-ins' editor window through the pipe)

#include "../src/language.h"
#include "../src/program/program.h"

#include <QApplication>
#include <QMessageBox>
#include <app_ffi.h>

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    // the standard widgets that remain (the source text box, scroll bars) in Fusion, the same on every system
    QApplication::setStyle(QStringLiteral("Fusion"));
    QApplication::setApplicationDisplayName(QStringLiteral("TexType"));
    // the windows close to the tray; the program ends from the tray's menu
    QApplication::setQuitOnLastWindowClosed(false);
    language::install(app, tt_windows_chinese() ? language::Shown::Chinese : language::Shown::English);
    program::Program program;
    QString error;
    const bool testDoor = QApplication::arguments().contains(QStringLiteral("--test-door"));
    switch (program.start(testDoor, &error)) {
    case program::Program::Started::Running: return 0;
    case program::Program::Started::Failed:
        QMessageBox::critical(nullptr, QApplication::applicationDisplayName(), error);
        return 1;
    case program::Program::Started::Yes: break;
    }
    program.showMain();
    return QApplication::exec();
}
