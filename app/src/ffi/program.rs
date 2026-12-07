//! The program (ui/window) starting the app: the add-ins' pipe and the requests run on the app's own threads, and the
//! windows the requests need are the program's, reached through the functions it hands over. The add-ins' editor
//! window answers with the user's outcome.

use super::c_string;
use crate::editor_window::{self, EditorInput, Outcome, TestReply, Windows};
use protocol::{EditorState, EditorTest};
use std::ffi::{c_char, c_void, CStr};
use std::ptr;
use std::sync::OnceLock;

/// What the program does for the app. The functions are called on the app's threads (the program moves the work to
/// its own) and live as long as the process; `context` is handed back to each.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtWindowCalls {
    pub context: *mut c_void,
    /// Shows the add-ins' editor window in front with a formula (UTF-8 LaTeX; null for a new formula) for text of this
    /// size in points.
    pub open: extern "C" fn(context: *mut c_void, latex: *const c_char, font_size_pt: f64),
    /// Brings the add-ins' editor window to the front.
    pub front: extern "C" fn(context: *mut c_void),
    /// The inserted formula cannot be written (UTF-8, worded for the user): the window keeps it and says why.
    pub refuse: extern "C" fn(context: *mut c_void, message: *const c_char),
    /// Hides the add-ins' editor window: the formula ended.
    pub hide: extern "C" fn(context: *mut c_void),
    /// Shows the main window (the program was started again).
    pub show_main: extern "C" fn(context: *mut c_void),
    /// The test door: does an action in the add-ins' editor window (UTF-8 JSON, core/protocol's `EditorTest`), then
    /// answers with `tt_test_reply(reply, state)`.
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
    fn open(&self, input: &EditorInput) {
        let latex = input.latex.as_deref().map(c_string);
        (self.0.open)(
            self.0.context,
            latex.as_ref().map_or(ptr::null(), |l| l.as_ptr()),
            input.font_size_pt,
        );
    }
    fn front(&self) {
        (self.0.front)(self.0.context);
    }
    fn refuse(&self, message: &str) {
        (self.0.refuse)(self.0.context, c_string(message).as_ptr());
    }
    fn hide(&self) {
        (self.0.hide)(self.0.context);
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

/// The answer to a test door action: the add-ins' editor window's state (UTF-8 JSON, core/protocol's `EditorState`;
/// `open` is the app's).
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
    editor_window::set_windows(Box::new(Calls(calls)));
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

/// The user inserted the open formula: its rows' LaTeX (UTF-8) at a size in points. The app converts it while the
/// window stays open, then hides the window, or refuses it with the reason.
///
/// # Safety
/// `latex` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_inserted(latex: *const c_char, font_size_pt: f64) {
    // SAFETY: NUL-terminated (above)
    let latex = unsafe { CStr::from_ptr(latex) }
        .to_string_lossy()
        .into_owned();
    editor_window::done(Outcome::Inserted {
        latex,
        font_size_pt,
    });
}

/// The user cancelled the open formula.
#[no_mangle]
pub extern "C" fn tt_editor_cancelled() {
    editor_window::done(Outcome::Cancelled);
}
