#include "program.h"

#include "../editor/editor_window.h"
#include "../formula/formula_rows.h"
#include "../recognition/recognizer.h"
#include "hotkey.h"
#include "../settings/settings_view.h"
#include "../texts.h"
#include "test_door.h"

#include <QAbstractNativeEventFilter>
#include <QApplication>
#include <QIcon>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMenu>
#include <QSystemTrayIcon>
#include <QTimer>
#include <QWindow>
#include <app_ffi.h>

#ifdef Q_OS_WIN
#include <windows.h>
#endif

namespace program {

namespace {

// how long a window stays on top when brought in front of the host
constexpr int TopmostMs = 300;
// the panel's gap to the caret's line, and how far left of the caret its edge is (logical pixels)
constexpr int CaretGap = 6;
constexpr int CaretInset = 24;
// the panel's shortcut as registered with Windows
constexpr int PanelHotkey = 0x7458;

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

// The window in front of the host: briefly topmost, as Windows otherwise flashes the taskbar button instead of raising
// the window of another process.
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

// The program the shortcut works for: one at a time (the program is single-instance).
Program *shortcutTarget = nullptr;

#ifdef Q_OS_WIN
// The shortcut, as Windows posts it to the program's thread.
class HotkeyFilter : public QAbstractNativeEventFilter {
public:
    bool nativeEventFilter(const QByteArray &, void *message, qintptr *) override
    {
        const MSG *msg = static_cast<MSG *>(message);
        if (msg->message != WM_HOTKEY || msg->wParam != PanelHotkey || !shortcutTarget) return false;
        shortcutTarget->summon();
        return true;
    }
};

void CALLBACK onForeground(HWINEVENTHOOK, DWORD, HWND, LONG, LONG, DWORD, DWORD)
{
    if (shortcutTarget) shortcutTarget->followForeground();
}

// The keyboard focus moved: followed when it went to another process's window (inside one window in front, WPS shows
// each document tab as a window of the process that runs it)
void CALLBACK onFocus(HWINEVENTHOOK, DWORD, HWND window, LONG, LONG, DWORD, DWORD)
{
    static DWORD last = 0;
    DWORD process = 0;
    GetWindowThreadProcessId(window, &process);
    if (process == last) return;
    last = process;
    if (shortcutTarget) shortcutTarget->followForeground();
}

// The window the user types in: the keyboard focus of the thread in front, which may be another process's window
// inside the window in front (WPS's main window holds a presentation as a window of wpp.exe, where that presentation's
// add-in runs, seen 2026-12-10); else the window in front.
HWND typingWindow()
{
    GUITHREADINFO info{};
    info.cbSize = sizeof info;
    if (GetGUIThreadInfo(0, &info) && info.hwndFocus) return info.hwndFocus;
    return GetForegroundWindow();
}

// The process of the window the user types in, and the file name of the program it runs (empty when it cannot be read).
std::pair<DWORD, QByteArray> foreground()
{
    DWORD process = 0;
    GetWindowThreadProcessId(typingWindow(), &process);
    QByteArray program;
    if (const HANDLE handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, process)) {
        wchar_t path[MAX_PATH];
        DWORD length = MAX_PATH;
        if (QueryFullProcessImageNameW(handle, 0, path, &length))
            program = QString::fromWCharArray(path, int(length)).section(QLatin1Char('\\'), -1).toUtf8();
        CloseHandle(handle);
    }
    return {process, program};
}
#endif

// The panel's shortcut from the settings file (empty when the file cannot be read).
QKeySequence panelShortcut()
{
    char *why = nullptr;
    const QByteArray json = taken(tt_settings_read(&why));
    tt_string_free(why);
    return QKeySequence::fromString(QJsonDocument::fromJson(json).object().value(QStringLiteral("panelShortcut")).toString(),
                                    QKeySequence::PortableText);
}

editor::EditorWindow::Mark markOf(int mark)
{
    switch (mark) {
    case TtMark_Display: return editor::EditorWindow::Mark::Display;
    case TtMark_Numbered: return editor::EditorWindow::Mark::Numbered;
    default: return editor::EditorWindow::Mark::Inline;
    }
}

TtMark ttMark(editor::EditorWindow::Mark mark)
{
    switch (mark) {
    case editor::EditorWindow::Mark::Display: return TtMark_Display;
    case editor::EditorWindow::Mark::Numbered: return TtMark_Numbered;
    case editor::EditorWindow::Mark::Inline: break;
    }
    return TtMark_Inline;
}

} // namespace

Program::Program()
{
    QApplication::setWindowIcon(QIcon(QStringLiteral(":/app/icon.ico")));
    recognizer_ = new recognition::Recognizer(this);
    panel_ = new editor::EditorWindow(layoutStore("panel"), editor::EditorWindow::Purpose::Panel, recognizer_);
    panel_->setWindowTitle(Texts::formulaPanel());
    panel_->setWindowFlags(Qt::Tool | Qt::FramelessWindowHint);
    main_ = new editor::EditorWindow(layoutStore("main"), editor::EditorWindow::Purpose::Copy, recognizer_);
    main_->setWindowTitle(QApplication::applicationDisplayName());
    main_->open(QString());
    // the settings in the main window, in the formula's place; each change reaches the panel at once
    settings_ = new settings::SettingsView(settingsStore(), addinsAccess(), recognizer_);
    main_->setSettingsView(settings_);
    connect(settings_, &settings::SettingsView::backWanted, main_, [this] { main_->showSettings(false); });
    connect(settings_, &settings::SettingsView::changed, this, &Program::applySettings);
    applySettings();
    connect(main_, &editor::EditorWindow::settingsWanted, this, &Program::showSettings);
    connect(panel_, &editor::EditorWindow::settingsWanted, this, &Program::showSettings);

    connect(panel_, &editor::EditorWindow::inserted, this, [](const QString &latex, editor::EditorWindow::Mark mark) {
        const QByteArray utf8 = latex.toUtf8();
        tt_panel_insert(utf8.constData(), ttMark(mark));
    });
    // Esc: back to the window the panel works for
    connect(panel_, &editor::EditorWindow::left, this, &Program::focusOwner);
    connect(panel_, &editor::EditorWindow::closed, this, [] { tt_panel_closed(); });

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
    shortcutTarget = nullptr;
    delete panel_;
    delete main_;
}

Program::Started Program::start(bool testDoor, QString *error)
{
    TtWindowCalls calls{};
    calls.context = this;
    calls.show = [](void *context, const TtPanelView *v) {
        const View view{v->window, v->caret_known, v->caret_left, v->caret_top, v->caret_right, v->caret_bottom, int(v->place),
                        v->text ? QString::fromUtf8(v->text) : QString(), int(v->mark), v->focus, v->numbering};
        later(context, [context, view] { of(context)->showPanel(view); });
    };
    calls.written = [](void *context, bool close) {
        later(context, [context, close] {
            of(context)->panel()->written();
            // the add-in closes the panel (it stops following the caret itself)
            if (close) of(context)->panel()->hide();
            // written: the document goes on where the formula went
            of(context)->focusOwner();
        });
    };
    calls.refuse = [](void *context, const char *message) {
        const QString text = QString::fromUtf8(message);
        later(context, [context, text] { of(context)->panel()->refuse(text); });
    };
    calls.hide = [](void *context) { later(context, [context] { of(context)->panel()->hide(); }); };
    calls.hosts_changed = [](void *context) { later(context, [context] { of(context)->followForeground(); }); };
    calls.show_main = [](void *context) { later(context, [context] { of(context)->showMain(); }); };
    calls.test = [](void *context, const char *action, TtTestReply *reply) {
        const QByteArray json(action);
        later(context, [context, json, reply] {
            program::testDoor(*of(context)->panel(), json, [reply](const QByteArray &state) { tt_test_reply(reply, state.constData()); });
        });
    };
    char *message = nullptr;
    const TtStart started = tt_app_start(calls, testDoor, &message);
    if (message) *error = QString::fromUtf8(message);
    tt_string_free(message);
    if (started == TtStart_Running) return Started::Running;
    if (started == TtStart_Failed) return Started::Failed;
    tray_->show();
#ifdef Q_OS_WIN
    shortcutTarget = this;
    static HotkeyFilter filter;
    qApp->installNativeEventFilter(&filter);
    // the window in front and the window typed in, as they change (the shortcut follows them); the hooks live as long as
    // the program
    SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, nullptr, onForeground, 0, 0, WINEVENT_OUTOFCONTEXT);
    SetWinEventHook(EVENT_OBJECT_FOCUS, EVENT_OBJECT_FOCUS, nullptr, onFocus, 0, 0, WINEVENT_OUTOFCONTEXT);
#endif
    return Started::Yes;
}

void Program::followForeground()
{
#ifdef Q_OS_WIN
    const auto [process, program] = foreground();
    // in front: a host window (the shortcut opens the panel) or the panel (it goes back to the host window)
    const bool wanted = panelInFront() || tt_panel_is_host(process, program.constData());
    if (wanted == hotkey_) return;
    if (hotkey_) {
        UnregisterHotKey(nullptr, PanelHotkey);
        hotkey_ = false;
        return;
    }
    // read when it is registered: a change in the settings applies the next time a host comes in front
    const std::optional<NativeKey> key = nativeKey(panelShortcut());
    hotkey_ = key && RegisterHotKey(nullptr, PanelHotkey, key->modifiers, key->key);
#endif
}

void Program::summon()
{
#ifdef Q_OS_WIN
    if (panelInFront()) return focusOwner();
    const auto [process, program] = foreground();
    tt_panel_summon(process, program.constData());
#endif
}

bool Program::panelInFront() const
{
#ifdef Q_OS_WIN
    return panel_->isVisible() && GetForegroundWindow() == reinterpret_cast<HWND>(panel_->winId());
#else
    return false;
#endif
}

void Program::focusOwner()
{
#ifdef Q_OS_WIN
    // the program in front may hand the foreground on: the panel is in front when the user leaves it or inserts
    if (ownerHandle_) SetForegroundWindow(reinterpret_cast<HWND>(ownerHandle_));
#endif
}

void Program::showPanel(const View &view)
{
    panel_->setNumbering(view.numbering);
    if (view.place == TtPlace_Equation) panel_->showEquation(view.text);
    else if (view.place == TtPlace_Unreadable) panel_->showUnreadable(view.text);
    else if (view.place == TtPlace_New) panel_->showNew(markOf(view.mark));
    const bool otherWindow = view.window != ownerHandle_;
#ifdef Q_OS_WIN
    // shown as far as Qt knows, but hidden by Windows with the window it was over (minimised): hidden here too, else it
    // would never come up again over another window
    if (otherWindow && panel_->isVisible() && !IsWindowVisible(reinterpret_cast<HWND>(panel_->winId()))) panel_->hide();
#endif
    // closed by the user: it follows the caret again once it is opened
    if (!panel_->isVisible() && !view.focus) return;
    if (otherWindow) {
        // owned by the host window: above it, minimised and restored with it
        delete owner_;
        owner_ = QWindow::fromWinId(WId(view.window));
        ownerHandle_ = view.window;
        panel_->winId();
        panel_->windowHandle()->setTransientParent(owner_);
    }
    // under the caret when it appears; while it shows, it stays where it is, also when it is opened again (the
    // shortcut, the ribbon), and moves only when the caret's line goes under it: then under that line (decided
    // 2026-12-07). Opened for another window (another document, another host), it goes under that window's caret.
    if (!view.focus) return stepAside(view);
    if (!panel_->isVisible() || otherWindow) {
        panel_->show();
        placePanel(view);
    }
    bringToFront(panel_);
    panel_->rows()->setFocus();
}

#ifdef Q_OS_WIN
namespace {

// The screen's work area at a point.
RECT workArea(POINT at)
{
    MONITORINFO monitor{};
    monitor.cbSize = sizeof monitor;
    GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &monitor);
    return monitor.rcWork;
}

// The panel's top under a line (above it when there is no room under it), inside the work area.
int topBeside(const RECT &line, int height, int gap, const RECT &work)
{
    int y = line.bottom + gap;
    if (y + height > work.bottom) y = line.top - gap - height;
    return qBound(int(work.top), y, int(work.bottom) - height);
}

} // namespace
#endif

void Program::placePanel(const View &view)
{
#ifdef Q_OS_WIN
    // in physical pixels, as the caret is given
    const HWND handle = reinterpret_cast<HWND>(panel_->winId());
    RECT own{};
    GetWindowRect(handle, &own);
    const int width = own.right - own.left;
    const int height = own.bottom - own.top;
    RECT line{view.left, view.top, view.right, view.bottom};
    if (!view.caretKnown) {
        RECT window{};
        GetWindowRect(reinterpret_cast<HWND>(view.window), &window);
        const POINT middle{(window.left + window.right) / 2, (window.top + window.bottom) / 2};
        line = {middle.x, middle.y, middle.x + 1, middle.y};
    }
    const RECT work = workArea(POINT{line.left, line.bottom});
    const qreal scale = panel_->devicePixelRatioF();
    const int x = qBound(int(work.left), int(line.left) - qRound(CaretInset * scale), int(work.right) - width);
    const int y = topBeside(line, height, qRound(CaretGap * scale), work);
    SetWindowPos(handle, nullptr, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
#else
    Q_UNUSED(view)
#endif
}

void Program::stepAside(const View &view)
{
#ifdef Q_OS_WIN
    if (!panel_->isVisible() || !view.caretKnown) return;
    const HWND handle = reinterpret_cast<HWND>(panel_->winId());
    RECT own{};
    GetWindowRect(handle, &own);
    RECT window{};
    GetWindowRect(reinterpret_cast<HWND>(view.window), &window);
    // a caret outside its window is not where the user types (scrolled away)
    if (view.bottom <= window.top || view.top >= window.bottom) return;
    // the line runs across the host window: a panel off the window (moved there by the user) is never in its way
    if (own.right <= window.left || own.left >= window.right) return;
    const int gap = qRound(CaretGap * panel_->devicePixelRatioF());
    if (own.bottom <= view.top - gap || own.top >= view.bottom + gap) return;
    const RECT line{view.left, view.top, view.right, view.bottom};
    const int y = topBeside(line, own.bottom - own.top, gap, workArea(POINT{view.left, view.bottom}));
    SetWindowPos(handle, nullptr, own.left, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
#else
    Q_UNUSED(view)
#endif
}

void Program::showMain()
{
    bringToFront(main_);
}

void Program::showSettings(bool recognition)
{
    if (!main_->settingsShown() || !main_->isVisible()) settings_->reload();
    if (recognition) settings_->openAt(settings::Section::Recognition);
    main_->showSettings(true);
    bringToFront(main_);
}

void Program::applySettings()
{
    QString error;
    const QJsonObject s = settingsStore().read(&error);
    // an unreadable file: typing stays as it is (the settings view says why)
    if (!error.isEmpty()) return;
    const formula::InputSwitches input = settings::inputSwitches(s);
    main_->setInput(input);
    panel_->setInput(input);
}

} // namespace program
