//! The program (ui/window) starting the app: the add-ins' pipe and the requests run on the app's own threads, and the
//! windows the requests need are the program's, reached through the functions it hands over. The formula panel answers
//! with what the user does in it.

use super::c_string;
use crate::panel::{self, PanelContent, PanelEvent, PanelView, TestReply, Windows};
use protocol::{EditorState, EditorTest, PanelMark, ScreenRect};
use std::ffi::{c_char, c_void, CStr};
use std::sync::OnceLock;

/// The shape a new formula is inserted in (core/protocol's `PanelMark`).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TtMark {
    Inline,
    Display,
    Numbered,
}

impl From<PanelMark> for TtMark {
    fn from(mark: PanelMark) -> Self {
        match mark {
            PanelMark::Inline => TtMark::Inline,
            PanelMark::Display => TtMark::Display,
            PanelMark::Numbered => TtMark::Numbered,
        }
    }
}

impl From<TtMark> for PanelMark {
    fn from(mark: TtMark) -> Self {
        match mark {
            TtMark::Inline => PanelMark::Inline,
            TtMark::Display => PanelMark::Display,
            TtMark::Numbered => PanelMark::Numbered,
        }
    }
}

/// What the caret is at, for the panel.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TtPlace {
    /// Text: the user's own formula, inserted as `mark`.
    New,
    /// An equation: `text` is its LaTeX, to edit.
    Equation,
    /// An equation that cannot be read: `text` says why.
    Unreadable,
}

/// The panel for a host window: the window that owns it, the caret's line on the screen (physical pixels), what the
/// caret is at, and whether the panel takes the focus.
#[repr(C)]
pub struct TtPanelView {
    pub window: u64,
    /// The host gives the caret's line (the four below); false: it gives none, they are 0.
    pub caret_known: bool,
    pub caret_left: i32,
    pub caret_top: i32,
    pub caret_right: i32,
    pub caret_bottom: i32,
    pub place: TtPlace,
    /// UTF-8; null for `New`.
    pub text: *const c_char,
    pub mark: TtMark,
    pub focus: bool,
    /// The host numbers display formulas (Word, WPS Writer): the panel offers the numbered toggle.
    pub numbering: bool,
}

/// What the program does for the app. The functions are called on the app's threads (the program moves the work to
/// its own) and live as long as the process; `context` is handed back to each.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtWindowCalls {
    pub context: *mut c_void,
    /// Shows the panel for a host window (`view` and its text live for the call only).
    pub show: extern "C" fn(context: *mut c_void, view: *const TtPanelView),
    /// The last insert was written: a new formula empties, an edited one stays; with `close` the panel closes.
    pub written: extern "C" fn(context: *mut c_void, close: bool),
    /// The last insert was not written (UTF-8, worded for the user): the panel keeps it and says why.
    pub refuse: extern "C" fn(context: *mut c_void, message: *const c_char),
    /// Hides the panel: the add-in it worked for went away.
    pub hide: extern "C" fn(context: *mut c_void),
    /// An add-in began or stopped waiting for the panel (`tt_panel_is_host` answers differently now).
    pub hosts_changed: extern "C" fn(context: *mut c_void),
    /// Shows the main window (the program was started again).
    pub show_main: extern "C" fn(context: *mut c_void),
    /// The test door: does an action in the panel (UTF-8 JSON, core/protocol's `EditorTest`), then answers with
    /// `tt_test_reply(reply, state)`.
    pub test: extern "C" fn(context: *mut c_void, action: *const c_char, reply: *mut TtTestReply),
}

/// Where a test door action's answer goes (opaque to C; answered once with `tt_test_reply`).
pub struct TtTestReply(TestReply);

struct Calls(TtWindowCalls);

// SAFETY: the program's functions may be called from any thread (above); the context is only handed back to them
unsafe impl Send for Calls {}
// SAFETY: as above
unsafe impl Sync for Calls {}

impl Windows for Calls {
    fn show(&self, view: &PanelView) {
        let (place, text, mark) = match &view.content {
            PanelContent::New { mark } => (TtPlace::New, None, TtMark::from(*mark)),
            PanelContent::Equation { latex } => {
                (TtPlace::Equation, Some(c_string(latex)), TtMark::Inline)
            }
            PanelContent::Unreadable { message } => {
                (TtPlace::Unreadable, Some(c_string(message)), TtMark::Inline)
            }
        };
        let caret = view.caret.unwrap_or(ScreenRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        });
        let c = TtPanelView {
            window: view.window,
            caret_known: view.caret.is_some(),
            caret_left: caret.left,
            caret_top: caret.top,
            caret_right: caret.right,
            caret_bottom: caret.bottom,
            place,
            text: text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            mark,
            focus: view.focus,
            numbering: view.numbering,
        };
        (self.0.show)(self.0.context, &c);
    }
    fn written(&self, close: bool) {
        (self.0.written)(self.0.context, close);
    }
    fn refuse(&self, message: &str) {
        (self.0.refuse)(self.0.context, c_string(message).as_ptr());
    }
    fn hide(&self) {
        (self.0.hide)(self.0.context);
    }
    fn hosts_changed(&self) {
        (self.0.hosts_changed)(self.0.context);
    }
    fn show_main(&self) {
        (self.0.show_main)(self.0.context);
    }
    fn test(&self, action: &EditorTest, reply: TestReply) {
        let json = c_string(&serde_json::to_string(action).expect("an action serializes"));
        (self.0.test)(
            self.0.context,
            json.as_ptr(),
            Box::into_raw(Box::new(TtTestReply(reply))),
        );
    }
}

/// The answer to a test door action: the panel's state (UTF-8 JSON, core/protocol's `EditorState`).
///
/// # Safety
/// `reply` came from the `test` call and is answered once; `state` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_test_reply(reply: *mut TtTestReply, state: *const c_char) {
    // SAFETY: made by Box::into_raw in `test`, answered once (above)
    let reply = unsafe { Box::from_raw(reply) };
    // SAFETY: NUL-terminated (above)
    let json = unsafe { CStr::from_ptr(state) }.to_string_lossy();
    match serde_json::from_str::<EditorState>(&json) {
        Ok(state) => reply.0.send(state),
        // a state the program wrote wrongly: the reply is dropped, and the client is refused
        Err(error) => eprintln!("the test door's state is not readable: {error}"),
    }
}

/// How the app started.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TtStart {
    /// The add-ins can reach it.
    Started,
    /// Another copy runs for this user; it was asked to show its main window, and this one should quit.
    Running,
    /// It could not start; the error says why.
    Failed,
}

/// The app's threads (the add-ins' pipe, the requests, the conversions, recognition and the models' download).
pub(super) fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("the app's threads start")
    })
}

/// Starts the app for the program, once: its windows are `calls`; `test_door` opens the test door (the Office runs).
/// On `Failed`, `*error` (when `error` is not null)
/// gets the reason, to free with `tt_string_free`.
///
/// # Safety
/// The functions in `calls` stay valid for the process's life; `error` is null or points to a writable pointer.
#[no_mangle]
#[cfg_attr(
    not(windows),
    expect(
        unused_variables,
        reason = "nothing can fail where the app serves no add-ins yet"
    )
)]
pub unsafe extern "C" fn tt_app_start(
    calls: TtWindowCalls,
    test_door: bool,
    error: *mut *mut c_char,
) -> TtStart {
    panel::set_windows(Box::new(Calls(calls)));
    // the Mac add-ins do not talk to the app yet: nothing to serve there
    #[cfg(windows)]
    if let Err(start) = crate::sessions::start(runtime(), test_door) {
        // the pipe exists: another copy serves this user
        if crate::sessions::show_running().is_ok() {
            return TtStart::Running;
        }
        if !error.is_null() {
            let message = format!("the add-ins' pipe could not be opened: {start}");
            // SAFETY: a writable pointer (above)
            unsafe { *error = c_string(&message).into_raw() };
        }
        return TtStart::Failed;
    }
    TtStart::Started
}

/// The user inserted from the panel: its rows' LaTeX (UTF-8) as `mark`. The add-in the panel works for writes it and
/// answers with `written` or `refuse`.
///
/// # Safety
/// `latex` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_panel_insert(latex: *const c_char, mark: TtMark) {
    // SAFETY: NUL-terminated (above)
    let latex = unsafe { CStr::from_ptr(latex) }
        .to_string_lossy()
        .into_owned();
    panel::event(PanelEvent::Insert {
        latex,
        mark: mark.into(),
    });
}

/// The user closed the panel.
#[no_mangle]
pub extern "C" fn tt_panel_closed() {
    panel::event(PanelEvent::Closed);
}

/// The panel's shortcut was pressed while the user typed in a window of `process`, running `program` (its file name,
/// UTF-8): that host's add-in is asked to open the panel. False when no add-in waits for it.
///
/// # Safety
/// `program` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_panel_summon(process: u32, program: *const c_char) -> bool {
    // SAFETY: NUL-terminated (above)
    let program = unsafe { CStr::from_ptr(program) }.to_string_lossy();
    panel::summon(process, &program)
}

/// Whether the window typed in (of `process`, running `program`: its file name, UTF-8) belongs to a host whose add-in
/// waits for the panel (the panel's shortcut works while the user types there).
///
/// # Safety
/// `program` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_panel_is_host(process: u32, program: *const c_char) -> bool {
    // SAFETY: NUL-terminated (above)
    let program = unsafe { CStr::from_ptr(program) }.to_string_lossy();
    panel::is_host(process, &program)
}
