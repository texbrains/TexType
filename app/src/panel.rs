//! The formula panel the add-ins share: one window of the program's (ui/window, Qt, through `ffi::program`), owned by
//! the host window it works for, under that window's caret. This keeps whose it is, passes what the caret is at in,
//! and passes what the user does out to the add-in it is for.
//!
//! Owns: which host process the panel works for (the one whose add-in sent the last `panel`), each add-in's waiting
//! `panelWait` (one per add-in process, on a connection the add-in keeps open), the user's actions back to the right
//! one, the panel's shortcut to the add-in whose host the user types in: the add-in in the process of the window with
//! the keyboard focus (in WPS's main window a presentation is a window of wpp.exe, where its add-in runs), else one of
//! that program's kind (WPS Writer runs its add-ins in another process than its document windows, measured 12-07).
//! Limits: the panel itself is ui/window; what an insert writes belongs to the add-in and `sessions`.
//!
//! An action that finds its add-in between two waits (still writing the last insert) is kept for its next wait. When
//! the add-in the panel works for goes away (its waiting connection drops: its host closed), the panel hides.

use protocol::{EditorState, EditorTest, Host, PanelAfter, PanelMark, ResponseBody, ScreenRect};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};
use tokio::sync::oneshot;

/// One add-in's connection to the app.
pub type Connection = u64;

/// What the panel shows: where, and for what.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelView {
    /// The host's top-level window, which owns the panel.
    pub window: u64,
    /// The caret's line on the screen (physical pixels): the panel goes under it; none when the host gives none.
    pub caret: Option<ScreenRect>,
    pub content: PanelContent,
    /// The panel comes to the front with the focus.
    pub focus: bool,
    /// The host numbers display formulas (Word, WPS Writer): the panel offers the numbered toggle.
    pub numbering: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PanelContent {
    /// The caret is in text: the user's formula (kept while the caret was on an equation), inserted as `mark`.
    New { mark: PanelMark },
    /// The caret is on an equation: its LaTeX, to edit.
    Equation { latex: String },
    /// The caret is on an equation that cannot be read: why (worded for the user).
    Unreadable { message: String },
}

/// What the user did in the panel.
#[derive(Debug, Clone, PartialEq)]
pub enum PanelEvent {
    Insert { latex: String, mark: PanelMark },
    Closed,
}

/// What the program's windows do when the app asks (called on the app's threads).
pub trait Windows: Send + Sync {
    /// Shows the panel for a host window.
    fn show(&self, view: &PanelView);
    /// The last insert was written: a new formula empties, an edited one stays; with `close` the panel closes.
    fn written(&self, close: bool);
    /// The last insert was not written: the panel keeps the formula and shows why.
    fn refuse(&self, message: &str);
    /// Hides the panel: its add-in went away.
    fn hide(&self);
    /// An add-in began or stopped waiting for the panel: the hosts the shortcut works in changed.
    fn hosts_changed(&self);
    /// Shows the main window (the user started the program again).
    fn show_main(&self);
    /// The test door: does `action` in the panel, then answers with its state.
    fn test(&self, action: &EditorTest, reply: TestReply);
}

/// Where the panel's state goes once a test door action is done.
pub struct TestReply(oneshot::Sender<EditorState>);

impl TestReply {
    pub fn send(self, state: EditorState) {
        // fails only when the test client went away
        let _ = self.0.send(state);
    }
}

/// An add-in's wait: its connection and host, and where its answer goes (none between two waits).
struct Waiting {
    connection: Connection,
    host: Host,
    answer: Option<oneshot::Sender<ResponseBody>>,
    /// An action that came while the add-in was not waiting.
    kept: Option<ResponseBody>,
}

/// The panel's owner and the waits, by host process.
struct State {
    owner: Option<u32>,
    waits: HashMap<u32, Waiting>,
}

static WINDOWS: OnceLock<Box<dyn Windows>> = OnceLock::new();
static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State {
        owner: None,
        waits: HashMap::new(),
    })
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().expect("panel state lock")
}

/// The program's windows; set once when the program starts the app.
pub fn set_windows(windows: Box<dyn Windows>) {
    if WINDOWS.set(windows).is_err() {
        panic!("the windows are set once");
    }
}

/// Whether the program has windows (the command line has none).
pub fn has_windows() -> bool {
    WINDOWS.get().is_some()
}

/// Shows the panel for a window of the host `process`; the panel works for that add-in from now on.
pub fn show(process: u32, view: &PanelView) {
    state().owner = Some(process);
    if let Some(windows) = WINDOWS.get() {
        windows.show(view);
    }
}

/// The wait of the add-in in host `process`, on `connection`, for the user's next action in the panel; `after` tells
/// the panel how the add-in's last insert ended. A wait the process had already is answered `cancelled`.
pub async fn wait(
    connection: Connection,
    process: u32,
    host: Host,
    after: Option<PanelAfter>,
) -> ResponseBody {
    if let (Some(after), Some(windows)) = (after, WINDOWS.get()) {
        if state().owner == Some(process) {
            match after {
                PanelAfter::Written { close } => windows.written(close),
                PanelAfter::Refused { message } => windows.refuse(&message),
            }
        }
    }
    let answer = {
        let mut state = state();
        let first = !state.waits.contains_key(&process);
        let waiting = state.waits.entry(process).or_insert(Waiting {
            connection,
            host,
            answer: None,
            kept: None,
        });
        waiting.connection = connection;
        if first {
            if let Some(windows) = WINDOWS.get() {
                windows.hosts_changed();
            }
        }
        if let Some(kept) = waiting.kept.take() {
            return kept;
        }
        let (sender, answer) = oneshot::channel();
        if let Some(earlier) = waiting.answer.replace(sender) {
            // fails only when that wait's add-in stopped waiting
            let _ = earlier.send(ResponseBody::Cancelled);
        }
        answer
    };
    answer.await.unwrap_or(ResponseBody::Cancelled)
}

/// The user's action in the panel, for the add-in the panel works for.
pub fn event(event: PanelEvent) {
    let body = match event {
        PanelEvent::Insert { latex, mark } => ResponseBody::PanelInsert { latex, mark },
        PanelEvent::Closed => ResponseBody::PanelClosed,
    };
    let mut state = state();
    if let Some(owner) = state.owner {
        deliver(&mut state, owner, body);
    }
}

/// The host a program is, by its file name (as the process of the window typed in runs it).
fn host_of(program: &str) -> Option<Host> {
    match program.to_ascii_lowercase().as_str() {
        "winword.exe" => Some(Host::Word),
        "wps.exe" => Some(Host::WpsWriter),
        "powerpnt.exe" => Some(Host::PowerPoint),
        "wpp.exe" => Some(Host::WpsPresentation),
        _ => None,
    }
}

/// The add-in the window typed in belongs to: the one in its `process`, else one of its `program`'s host.
fn add_in_in_front(state: &State, process: u32, program: &str) -> Option<u32> {
    if state.waits.contains_key(&process) {
        return Some(process);
    }
    let host = host_of(program)?;
    state
        .waits
        .iter()
        .find(|(_, waiting)| waiting.host == host)
        .map(|(process, _)| *process)
}

/// The panel's shortcut was pressed while the user typed in a window of `process` running `program` (its file name):
/// that host's add-in is asked to open the panel. False when no add-in waits for it.
pub fn summon(process: u32, program: &str) -> bool {
    let mut state = state();
    let Some(add_in) = add_in_in_front(&state, process, program) else {
        return false;
    };
    deliver(&mut state, add_in, ResponseBody::PanelSummon);
    true
}

/// Whether the window typed in (of `process`, running `program`) belongs to a host whose add-in waits for the panel.
pub fn is_host(process: u32, program: &str) -> bool {
    add_in_in_front(&state(), process, program).is_some()
}

fn deliver(state: &mut State, process: u32, body: ResponseBody) {
    let Some(waiting) = state.waits.get_mut(&process) else {
        return;
    };
    match waiting.answer.take() {
        Some(answer) => {
            if let Err(body) = answer.send(body) {
                // the wait was dropped: kept for the next one
                waiting.kept = Some(body);
            }
        }
        None => waiting.kept = Some(body),
    }
}

/// `connection` went away: when it was its process's waiting one, that add-in is gone, and the panel hides when it
/// worked for it.
pub fn disconnected(connection: Connection) {
    let mut state = state();
    let Some(process) = state
        .waits
        .iter()
        .find(|(_, waiting)| waiting.connection == connection)
        .map(|(process, _)| *process)
    else {
        return;
    };
    state.waits.remove(&process);
    let owned = state.owner == Some(process);
    if owned {
        state.owner = None;
    }
    drop(state);
    if let Some(windows) = WINDOWS.get() {
        if owned {
            windows.hide();
        }
        windows.hosts_changed();
    }
}

/// Shows the main window (another copy of the program was started).
pub fn show_main() {
    if let Some(windows) = WINDOWS.get() {
        windows.show_main();
    }
}

/// The test door: `action` done in the panel, and its state then (none: the panel did not answer).
pub async fn test(action: EditorTest) -> Option<EditorState> {
    let (reply, answer) = oneshot::channel();
    WINDOWS.get()?.test(&action, TestReply(reply));
    answer.await.ok()
}

#[cfg(test)]
mod tests {
    use super::host_of;
    use protocol::Host;

    #[test]
    fn the_program_in_front_names_its_host() {
        assert_eq!(host_of("WINWORD.EXE"), Some(Host::Word));
        // WPS runs its add-ins in another wps.exe than its document windows: the program names the host
        assert_eq!(host_of("wps.exe"), Some(Host::WpsWriter));
        assert_eq!(host_of("POWERPNT.EXE"), Some(Host::PowerPoint));
        assert_eq!(host_of("wpp.exe"), Some(Host::WpsPresentation));
        assert_eq!(host_of("chrome.exe"), None);
    }
}
