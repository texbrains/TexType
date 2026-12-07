#include "program.h"

#include "../editor/editor_window.h"
#include "../recognition/recognizer.h"
#include "../settings/settings_window.h"
#include "../texts.h"
#include "test_door.h"

#include <QApplication>
#include <QIcon>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMenu>
#include <QSystemTrayIcon>
#include <QTimer>
#include <app_ffi.h>

#ifdef Q_OS_WIN
#include <windows.h>
#endif

namespace program {

namespace {

// how long the add-ins' window stays on top when brought in front of the host
constexpr int TopmostMs = 300;

// A text the app handed over, freed.
QByteArray taken(char *text)
{
    const QByteArray bytes = text ? QByteArray(text) : QByteArray();
    tt_string_free(text);
    return bytes;
}

// A window's layout in the app's settings file, by the window's name: "editor" (the add-ins' window), "main".
editor::EditorWindow::LayoutStore layoutStore(const char *name)
{
    const QByteArray settings = taken(tt_settings_path());
    const QByteArray window(name);
    return {[settings, window] {
                const QByteArray json = taken(tt_layout_read(settings.constData(), window.constData()));
                return json.isEmpty() ? QJsonValue() : QJsonValue(QJsonDocument::fromJson(json).object());
            },
            [settings, window](const QJsonValue &layout) {
                const QByteArray json = layout.isNull() ? QByteArray() : QJsonDocument(layout.toObject()).toJson(QJsonDocument::Compact);
                tt_layout_write(settings.constData(), window.constData(), layout.isNull() ? nullptr : json.constData());
            }};
}

// The settings file through the app.
settings::Store settingsStore()
{
    return {[](QString *error) {
                char *why = nullptr;
                const QByteArray json = taken(tt_settings_read(&why));
                *error = QString::fromUtf8(taken(why));
                return QJsonDocument::fromJson(json).object();
            },
            [](const QJsonObject &s) {
                char *why = nullptr;
                tt_settings_write(QJsonDocument(s).toJson(QJsonDocument::Compact).constData(), &why);
                return QString::fromUtf8(taken(why));
            }};
}

// The add-ins' registration (Windows).
settings::Addins addinsAccess()
{
#ifdef Q_OS_WIN
    return {[] { return QJsonDocument::fromJson(taken(tt_install_state())).array(); },
            [](const QString &host) {
                char *why = nullptr;
                tt_install_repair(host.toUtf8().constData(), &why);
                return QString::fromUtf8(taken(why));
            }};
#else
    return {};
#endif
}

// The window in front of the host. The add-in allows this (AllowSetForegroundWindow) before it asks; briefly topmost,
// as Windows otherwise flashes the taskbar button instead of raising the window of another process.
void bringToFront(QWidget *window)
{
    window->show();
    window->setWindowState(window->windowState() & ~Qt::WindowMinimized);
    window->raise();
    window->activateWindow();
#ifdef Q_OS_WIN
    const HWND handle = reinterpret_cast<HWND>(window->winId());
    SetWindowPos(handle, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    SetForegroundWindow(handle);
    QTimer::singleShot(TopmostMs, window, [handle] { SetWindowPos(handle, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE); });
#endif
}

// The app's calls, on its threads: each is moved to the program's thread.
Program *of(void *context)
{
    return static_cast<Program *>(context);
}

template <typename F> void later(void *context, F &&work)
{
    QMetaObject::invokeMethod(of(context), std::forward<F>(work), Qt::QueuedConnection);
}

} // namespace

Program::Program()
{
    QApplication::setWindowIcon(QIcon(QStringLiteral(":/app/icon.ico")));
    recognizer_ = new recognition::Recognizer(this);
    addins_ = new editor::EditorWindow(layoutStore("editor"));
    addins_->setWindowTitle(QApplication::applicationDisplayName());
    main_ = new editor::EditorWindow(layoutStore("main"), editor::EditorWindow::Purpose::Copy, recognizer_);
    main_->setWindowTitle(QApplication::applicationDisplayName());
    main_->open(QString(), 12);
    settings_ = new settings::SettingsWindow(settingsStore(), addinsAccess(), recognizer_);
    connect(main_, &editor::EditorWindow::settingsWanted, this, &Program::showSettings);

    connect(addins_, &editor::EditorWindow::inserted, this, [](const QString &latex, double pt) {
        const QByteArray utf8 = latex.toUtf8();
        tt_editor_inserted(utf8.constData(), pt);
    });
    connect(addins_, &editor::EditorWindow::cancelled, this, [] { tt_editor_cancelled(); });

    tray_ = new QSystemTrayIcon(QApplication::windowIcon(), this);
    tray_->setToolTip(QApplication::applicationDisplayName());
    auto *menu = new QMenu;
    menu->addAction(Texts::openMainWindow(), this, &Program::showMain);
    menu->addSeparator();
    menu->addAction(Texts::quit(), qApp, &QApplication::quit);
    tray_->setContextMenu(menu);
    connect(tray_, &QSystemTrayIcon::activated, this, [this](QSystemTrayIcon::ActivationReason reason) {
        if (reason == QSystemTrayIcon::Trigger) showMain();
    });
}

Program::~Program()
{
    delete tray_->contextMenu();
    delete addins_;
    delete main_;
    delete settings_;
}

Program::Started Program::start(bool testDoor, QString *error)
{
    TtWindowCalls calls{};
    calls.context = this;
    calls.open = [](void *context, const char *latex, double pt) {
        const QString text = latex ? QString::fromUtf8(latex) : QString();
        later(context, [context, text, pt] { of(context)->open(text, pt); });
    };
    calls.front = [](void *context) { later(context, [context] { of(context)->front(); }); };
    calls.refuse = [](void *context, const char *message) {
        const QString text = QString::fromUtf8(message);
        later(context, [context, text] { of(context)->refuse(text); });
    };
    calls.hide = [](void *context) { later(context, [context] { of(context)->hide(); }); };
    calls.show_main = [](void *context) { later(context, [context] { of(context)->showMain(); }); };
    calls.test = [](void *context, const char *action, TtTestReply *reply) {
        const QByteArray json(action);
        later(context, [context, json, reply] {
            program::testDoor(*of(context)->addins(), json, [reply](const QByteArray &state) { tt_test_reply(reply, state.constData()); });
        });
    };
    char *message = nullptr;
    const TtStart started = tt_app_start(calls, testDoor, &message);
    if (message) *error = QString::fromUtf8(message);
    tt_string_free(message);
    if (started == TtStart_Running) return Started::Running;
    if (started == TtStart_Failed) return Started::Failed;
    tray_->show();
    return Started::Yes;
}

void Program::showMain()
{
    bringToFront(main_);
}

void Program::showSettings(bool recognition)
{
    if (!settings_->isVisible()) settings_->reload();
    if (recognition) settings_->openAt(settings::Section::Recognition);
    bringToFront(settings_);
}

void Program::open(const QString &latex, double fontSizePt)
{
    addins_->open(latex, fontSizePt);
    bringToFront(addins_);
}

void Program::front()
{
    bringToFront(addins_);
}

void Program::refuse(const QString &message)
{
    addins_->refuse(message);
}

void Program::hide()
{
    addins_->hide();
}

} // namespace program
