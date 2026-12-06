//! The formula editor window an add-in opens for one formula: the window is the program's (ui/window, Qt, through
//! `ffi::program`); this keeps the formula open in it, passes the formula in and the user's outcome out.
//!
//! Owns: one formula at a time in the add-ins' window; the outcome back to the waiting request.
//! Limits: the editor itself is ui/window; what happens to the result belongs to `sessions`.
//!
//! The window is shown for a formula and hidden again when the user cancels or the inserted formula is accepted. The
//! caller accepts an insert by converting it while the window is still open: a formula that cannot be converted stays
//! in the window, which shows why. Closing the window with the title bar inserts a changed formula and cancels
//! otherwise (the window decides), so the user's edits are not lost.

use protocol::{EditorState, EditorTest};
use std::future::Future;
use std::sync::{Mutex, OnceLock};
use tokio::sync::{mpsc, oneshot};

/// The formula the editor opens with.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorInput {
    /// The formula's LaTeX, or none for a new formula.
    pub latex: Option<String>,
    /// The size of the text the formula goes into, in points.
    pub font_size_pt: f64,
}

/// How the user left the formula.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Inserted: its rows as LaTeX and the size chosen for it.
    Inserted {
        latex: String,
        font_size_pt: f64,
    },
    Cancelled,
}

/// What the program's windows do when the app asks (called on the app's threads).
pub trait Windows: Send + Sync {
    /// Shows the add-ins' window in front with a formula.
    fn open(&self, input: &EditorInput);
    /// Brings the add-ins' window to the front (another formula asked while one is open).
    fn front(&self);
    /// The inserted formula cannot be written: the window keeps it and shows why.
    fn refuse(&self, message: &str);
    /// Hides the add-ins' window: the formula ended.
    fn hide(&self);
    /// Shows the main window (the user started the program again).
    fn show_main(&self);
    /// The test door: does `action` in the add-ins' window, then answers with its state.
    fn test(&self, action: &EditorTest, reply: TestReply);
}

/// Where the window's state goes once a test door action is done.
pub struct TestReply(oneshot::Sender<EditorState>);

impl TestReply {
    pub fn send(self, state: EditorState) {
        // fails only when the test client went away
        let _ = self.0.send(state);
    }
}

/// Why a formula could not be edited.
#[derive(Debug)]
pub enum EditError {
    /// Another formula is open; its window has been brought to the front.
    Busy,
    /// The app runs without windows (the command line).
    NoWindow,
}

static WINDOWS: OnceLock<Box<dyn Windows>> = OnceLock::new();
/// The open formula's channel to its waiting request, if one is open.
static OPEN: Mutex<Option<mpsc::UnboundedSender<Outcome>>> = Mutex::new(None);

/// The program's windows; set once when the program starts the app.
pub fn set_windows(windows: Box<dyn Windows>) {
    if WINDOWS.set(windows).is_err() {
        panic!("the windows are set once");
    }
}

/// Opens `input` in the editor until the user cancels it (`None`) or inserts a formula `accept` takes: `accept` gets
/// the inserted LaTeX and size while the window stays open; its error message goes to the window, which keeps the
/// formula for the user to correct.
pub async fn edit<T, A, F>(input: EditorInput, mut accept: A) -> Result<Option<T>, EditError>
where
    A: FnMut(String, f64) -> F,
    F: Future<Output = Result<T, String>>,
{
    let windows = WINDOWS.get().ok_or(EditError::NoWindow)?;
    let mut outcomes = {
        let mut open = OPEN.lock().expect("editor state lock");
        if open.is_some() {
            windows.front();
            return Err(EditError::Busy);
        }
        let (sender, outcomes) = mpsc::unbounded_channel();
        *open = Some(sender);
        outcomes
    };
    windows.open(&input);
    let result = loop {
        // the channel closes without an outcome only when the formula was aborted
        match outcomes.recv().await.unwrap_or(Outcome::Cancelled) {
            Outcome::Cancelled => break None,
            Outcome::Inserted {
                latex,
                font_size_pt,
            } => match accept(latex, font_size_pt).await {
                Ok(accepted) => break Some(accepted),
                Err(message) => windows.refuse(&message),
            },
        }
    };
    OPEN.lock().expect("editor state lock").take();
    windows.hide();
    Ok(result)
}

/// The user inserted or cancelled the open formula (none open: nothing happens).
pub fn done(outcome: Outcome) {
    if let Some(open) = OPEN.lock().expect("editor state lock").as_ref() {
        // fails only when the request stopped waiting (its add-in went away)
        let _ = open.send(outcome);
    }
}

/// Ends the open formula without a result and hides the window: its add-in went away, and the `edit` waiting for it
/// was dropped with the request.
pub fn abort() {
    if OPEN.lock().expect("editor state lock").take().is_some() {
        if let Some(windows) = WINDOWS.get() {
            windows.hide();
        }
    }
}

/// Shows the main window (another copy of the program was started).
pub fn show_main() {
    if let Some(windows) = WINDOWS.get() {
        windows.show_main();
    }
}

/// The test door: `action` done in the add-ins' window, and its state then (none: the window did not answer).
pub async fn test(action: EditorTest) -> Option<EditorState> {
    let (reply, answer) = oneshot::channel();
    WINDOWS.get()?.test(&action, TestReply(reply));
    let mut state = answer.await.ok()?;
    state.open = OPEN.lock().expect("editor state lock").is_some();
    Some(state)
}
