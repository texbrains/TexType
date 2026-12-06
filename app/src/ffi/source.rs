//! The LaTeX source dock for the editor window: the rows as source, the source's text applied as it is typed (a
//! complete draft replaces the rows, an incomplete one previews), and the completions of a command typed in it.
//! What a call hands out lives until the next call of the same kind on the same rows.

use super::c_string;
use super::rows::{live, text_of, TtRows};
use editing::rows::SourceDraft;
use editing::source::complete::complete;
use std::ffi::c_char;
use std::ptr;

/// What a draft of the source did to the rows.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TtSourceState {
    /// complete: the rows are the draft's
    Applied,
    /// not complete: the rows show its preview, read only, until it is complete or `tt_rows_end_preview`
    Preview,
    /// not even a preview: the rows stay as they were; the window shows the draft's text in their place
    Unclosed,
}

/// A draft's outcome and why it is not complete (UTF-8, an error code of the draft check; null when applied).
#[repr(C)]
pub struct TtSourceDraft {
    pub state: TtSourceState,
    pub error: *const c_char,
}

/// A completion: the command it is listed as, what it puts in (each field between U+0001 and U+0002, its default
/// text between), what its row draws (LaTeX).
#[repr(C)]
pub struct TtCompletion {
    pub label: *const c_char,
    pub text: *const c_char,
    pub preview: *const c_char,
}

/// The rows as LaTeX source (each in its wrapper, indented, in the user's spelling); free with `tt_string_free`.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_source(rows: *mut TtRows) -> *mut c_char {
    // SAFETY: live (above)
    c_string(&unsafe { live(rows) }.rows.source()).into_raw()
}

/// The source's text (UTF-8) applied to the rows.
///
/// # Safety
/// `rows` is live; `text` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_apply_source(
    rows: *mut TtRows,
    text: *const c_char,
) -> TtSourceDraft {
    // SAFETY: live; NUL-terminated (above)
    let (r, text) = unsafe { (live(rows), text_of(text).unwrap_or_default()) };
    let (state, error) = match r.rows.apply_source(&text) {
        SourceDraft::Applied => (TtSourceState::Applied, None),
        SourceDraft::Preview(e) => (TtSourceState::Preview, Some(e)),
        SourceDraft::Unclosed(e) => (TtSourceState::Unclosed, Some(e)),
    };
    r.sync();
    r.draft_error = c_string(error.unwrap_or_default());
    TtSourceDraft {
        state,
        error: error.map_or(ptr::null(), |_| r.draft_error.as_ptr()),
    }
}

/// The preview ends: the rows are their own again.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_end_preview(rows: *mut TtRows) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    r.rows.end_preview();
    r.sync();
}

/// Whether the rows show a draft's preview.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_previewing(rows: *mut TtRows) -> bool {
    // SAFETY: live (above)
    unsafe { live(rows) }.rows.previewing()
}

/// The completions of a command typed in the source (UTF-8 with its backslash: `\fr`, `\begin{ma`), best first;
/// `*count` gets their number (none for less than two characters).
///
/// # Safety
/// `rows` is live; `typed` is a NUL-terminated string; `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_source_completions(
    rows: *mut TtRows,
    typed: *const c_char,
    count: *mut usize,
) -> *const TtCompletion {
    // SAFETY: live; NUL-terminated (above)
    let (r, typed) = unsafe { (live(rows), text_of(typed).unwrap_or_default()) };
    let found = complete(&typed, r.rows.exam_zh);
    r.completion_texts = found
        .iter()
        .flat_map(|c| [c_string(&c.label), c_string(&c.text), c_string(&c.preview)])
        .collect();
    r.completions = r
        .completion_texts
        .chunks(3)
        .map(|t| TtCompletion {
            label: t[0].as_ptr(),
            text: t[1].as_ptr(),
            preview: t[2].as_ptr(),
        })
        .collect();
    // SAFETY: a writable count (above)
    unsafe { *count = r.completions.len() };
    r.completions.as_ptr()
}

/// The level (in steps of two spaces) a line of the source is indented to after the source above it (UTF-8).
///
/// # Safety
/// `before` and `line` are NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn tt_source_line_level(before: *const c_char, line: *const c_char) -> usize {
    // SAFETY: NUL-terminated (above)
    let (before, line) = unsafe {
        (
            text_of(before).unwrap_or_default(),
            text_of(line).unwrap_or_default(),
        )
    };
    editing::source::format::line_level(&before, &line)
}

/// Source copied out of the dock as other programs read it (bold spelled portably); free with `tt_string_free`.
///
/// # Safety
/// `text` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_source_portable(text: *const c_char) -> *mut c_char {
    // SAFETY: NUL-terminated (above)
    let text = unsafe { text_of(text).unwrap_or_default() };
    c_string(&editing::source::format::portable_bold(&text)).into_raw()
}
