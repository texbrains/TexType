//! The formula rows being edited (core/editing's rows) for the editor window: keys, text, the mouse, styles, the
//! clipboard and undo go in; each row's frame and drawing, the caret, the markers, the selection and the candidates
//! come out. Points and sizes are logical px of the rows' area; a row's caret, markers and selection are px from its
//! formula's reference point.
//!
//! Memory: what a call hands out (views, rectangles, candidates, copied text) lives until the next call that changes
//! the rows or asks for the same thing again; the rows are freed with `tt_rows_free`.

use super::{
    c_string, engine_options, measure_installed_fonts, tt_view_of, TtExtent, TtLetter, TtView,
};
use editing::editor::{Key, Modifiers};
use editing::rows::{Pasted, Rows};
use std::ffi::{c_char, CStr, CString};
use std::ptr;

/// How the rows are drawn.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtRowsOptions {
    pub letter: TtLetter,
    /// device pixels per logical pixel (clicks are counted in device pixels, as AxMath counts them)
    pub device_pixel_ratio: f64,
}

/// How typing behaves (the user's input settings).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtInputSwitches {
    /// a word confirmed with Space becomes its command (alpha -> \alpha)
    pub escapes: bool,
    /// units, function names and the like are set upright as typed
    pub upright: bool,
    /// a superscript, a subscript, an accent, a font command is left once typed in
    pub exit_superscript: bool,
    pub exit_subscript: bool,
    pub exit_accent: bool,
    pub exit_font_command: bool,
}

/// A key that is not a character.
#[repr(C)]
#[derive(Clone, Copy)]
pub enum TtKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Tab,
    Backspace,
    Delete,
    Enter,
    Escape,
}

/// The modifier keys held with a key.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// How the rows place their formulas.
#[repr(C)]
#[derive(Clone, Copy)]
pub enum TtAlignment {
    Left,
    Center,
    Right,
}

/// A row: its top and height (the hairline under it not included), where its hairline runs (between the insets), its
/// formula's reference point and how far the formula's drawing (with every caret and marker) reaches from it.
#[repr(C)]
pub struct TtRowFrame {
    pub top: f64,
    pub height: f64,
    pub rule_left: f64,
    pub rule_right: f64,
    pub x: f64,
    pub baseline: f64,
    pub extent: TtExtent,
}

/// A candidate of the command being typed: its command and the LaTeX its cell draws (UTF-8, empty: it draws nothing by
/// itself), its number on the page the number keys pick from (0: none), whether it is the current one.
#[repr(C)]
pub struct TtCandidate {
    pub command: *const c_char,
    pub preview: *const c_char,
    pub number: u32,
    pub current: bool,
}

/// A style button on the selection.
#[repr(C)]
#[derive(Clone, Copy)]
pub enum TtSelectionStyle {
    Bold,
    Italic,
    Color,
    Background,
}

/// The caret to draw, px from the formula's reference point: the bar at x from top to bottom (`left`: it stands left
/// of x, against an empty slot's marker, else centred on it), as wide as `scale` of the formula's caret, and with
/// `line` a line from line_x0 to line_x1 along the bar's foot.
#[repr(C)]
pub struct TtCaret {
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
    pub scale: f64,
    pub left: bool,
    pub line: bool,
    pub line_x0: f64,
    pub line_x1: f64,
}

/// A rectangle, px from the formula's reference point; `selected`: an empty slot's marker the caret is in.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtRect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub selected: bool,
}

/// What a copy puts on the clipboard (UTF-8; null: that format is not given): text for other programs, the LaTeX,
/// MathML, and a selection across rows as rows (`{"version":1,"lines":[...]}`, the clipboard type
/// application/x-kernel-multiline-latex).
#[repr(C)]
pub struct TtCopied {
    pub text: *const c_char,
    pub latex: *const c_char,
    pub mathml: *const c_char,
    pub rows: *const c_char,
}

/// The formula rows being edited (opaque to C).
pub struct TtRows {
    pub(super) rows: Rows,
    /// where the rows stand now (the room alignment markers add moves what is drawn after them)
    frames: Vec<editing::rows::RowFrame>,
    views: Vec<TtView>,
    rects: Vec<TtRect>,
    candidates: Vec<TtCandidate>,
    texts: Vec<CString>,
    copied: Vec<Option<CString>>,
    /// the source's completions and their texts, the last draft's error
    pub(super) completions: Vec<super::source::TtCompletion>,
    pub(super) completion_texts: Vec<CString>,
    pub(super) draft_error: CString,
}

impl TtRows {
    /// The drawings after a change (every row lays its formula out itself), moved by the room alignment markers add.
    pub(super) fn sync(&mut self) {
        self.frames = self.rows.frames();
        self.views = self
            .rows
            .rows
            .iter()
            .zip(&self.frames)
            .map(|(r, f)| {
                let mut view = tt_view_of(r.editor.model.view.as_ref().expect("laid out"));
                for item in &mut view.items {
                    item.x = f.shifted(item.x, false);
                }
                view
            })
            .collect();
    }

    fn rect(&self, row: usize, r: typeset::geometry::Rect, selected: bool) -> TtRect {
        let px = self.rows.px_per_sp();
        let f = &self.frames[row];
        TtRect {
            x0: f.shifted(r.x0 * px, false),
            y0: r.y0 * px,
            x1: f.shifted(r.x1 * px, true),
            y1: r.y1 * px,
            selected,
        }
    }
}

/// A live rows object from a C pointer.
///
/// # Safety
/// `rows` came from `tt_rows_new` and is not freed.
pub(super) unsafe fn live<'a>(rows: *mut TtRows) -> &'a mut TtRows {
    // SAFETY: the caller hands a live object (above)
    unsafe { &mut *rows }
}

/// A NUL-terminated string from C, or None for null.
///
/// # Safety
/// `text` is null or a NUL-terminated string.
pub(super) unsafe fn text_of(text: *const c_char) -> Option<String> {
    // SAFETY: null or NUL-terminated (above)
    (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    })
}

fn modifiers(m: TtModifiers) -> Modifiers {
    Modifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
    }
}

/// One row holding a formula (UTF-8 LaTeX), laid out, the caret at its end; null on failure with `*error` (when
/// `error` is not null) the engine's message, to free with `tt_string_free`.
///
/// # Safety
/// `latex` is a NUL-terminated string; `error` is null or points to a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_new(
    latex: *const c_char,
    options: TtRowsOptions,
    error: *mut *mut c_char,
) -> *mut TtRows {
    measure_installed_fonts();
    // SAFETY: a NUL-terminated string (above)
    let latex = unsafe { text_of(latex) }.unwrap_or_default();
    match Rows::new(&latex, engine_options(true, 16.0, options.letter)) {
        Ok(mut rows) => {
            rows.metrics.device_pixel_ratio = options.device_pixel_ratio;
            let mut r = TtRows {
                rows,
                frames: Vec::new(),
                views: Vec::new(),
                rects: Vec::new(),
                candidates: Vec::new(),
                texts: Vec::new(),
                copied: Vec::new(),
                completions: Vec::new(),
                completion_texts: Vec::new(),
                draft_error: CString::default(),
            };
            r.sync();
            Box::into_raw(Box::new(r))
        }
        Err(message) => {
            if !error.is_null() {
                // SAFETY: a writable pointer (above)
                unsafe { *error = c_string(&message).into_raw() };
            }
            ptr::null_mut()
        }
    }
}

/// Frees rows from `tt_rows_new` (null is allowed).
///
/// # Safety
/// `rows` came from `tt_rows_new` and is not used after.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_free(rows: *mut TtRows) {
    if !rows.is_null() {
        // SAFETY: made by Box::into_raw in tt_rows_new, freed once (above)
        drop(unsafe { Box::from_raw(rows) });
    }
}

/// The area's width, px (the formulas are placed in it).
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_set_width(rows: *mut TtRows, width: f64) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    r.rows.metrics.width = width;
    r.sync();
}

/// The zoom (the formulas' size is 54 px times it): every formula laid out again.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_set_zoom(rows: *mut TtRows, zoom: f64) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    r.rows.set_zoom(zoom);
    r.sync();
}

/// How the formulas are placed between the insets.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_set_alignment(rows: *mut TtRows, alignment: TtAlignment) {
    use editing::rows::layout::Alignment;
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    r.rows.metrics.alignment = match alignment {
        TtAlignment::Left => Alignment::Left,
        TtAlignment::Center => Alignment::Center,
        TtAlignment::Right => Alignment::Right,
    };
    r.sync();
}

/// How many rows there are.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_count(rows: *mut TtRows) -> usize {
    // SAFETY: live (above)
    unsafe { live(rows) }.rows.rows.len()
}

/// The row holding the caret (or the focus of a selection across rows).
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_active(rows: *mut TtRows) -> usize {
    // SAFETY: live (above)
    unsafe { live(rows) }.rows.active
}

/// Every row's frame into `frames` (room for `tt_rows_count` of them); returns the rows' whole height with the room
/// above and below them.
///
/// # Safety
/// `rows` is live; `frames` points to that many writable frames.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_frames(rows: *mut TtRows, frames: *mut TtRowFrame) -> f64 {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let all = r.rows.frames();
    for (i, f) in all.iter().enumerate() {
        // SAFETY: room for every row (above)
        unsafe {
            *frames.add(i) = TtRowFrame {
                top: f.top,
                height: f.height,
                rule_left: r.rows.metrics.inset_left,
                rule_right: r.rows.metrics.width - r.rows.metrics.inset_right,
                x: f.x,
                baseline: f.baseline,
                extent: TtExtent {
                    left: f.extent.left,
                    right: f.extent.right,
                    ascent: f.extent.ascent,
                    descent: f.extent.descent,
                },
            };
        }
    }
    r.rows.height(&all)
}

/// What a row's formula draws (placeholders left out: their markers are `tt_rows_markers`).
///
/// # Safety
/// `rows` is live; `row` is below `tt_rows_count`.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_view(rows: *mut TtRows, row: usize) -> *const TtView {
    // SAFETY: live (above)
    &unsafe { live(rows) }.views[row]
}

/// The caret into `*caret` (in the active row); false when none is shown (a range is selected).
///
/// # Safety
/// `rows` is live; `caret` points to a writable TtCaret.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_caret(rows: *mut TtRows, caret: *mut TtCaret) -> bool {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    if r.rows.across().is_some() {
        return false;
    }
    let Some(c) = editing::shapes::caret(&r.rows.active_editor().model) else {
        return false;
    };
    let px = r.rows.px_per_sp();
    let f = &r.frames[r.rows.active];
    let (x0, x1) = c.line.unwrap_or((0.0, 0.0));
    // SAFETY: a writable TtCaret (above)
    unsafe {
        *caret = TtCaret {
            x: f.shifted(c.x * px, false),
            top: c.top * px,
            bottom: c.bottom * px,
            scale: c.scale,
            left: c.left,
            line: c.line.is_some(),
            line_x0: f.shifted(x0 * px, false),
            line_x1: f.shifted(x1 * px, true),
        };
    }
    true
}

/// A row's empty-slot markers; `*count` gets their number.
///
/// # Safety
/// `rows` is live; `row` is below `tt_rows_count`; `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_markers(
    rows: *mut TtRows,
    row: usize,
    count: *mut usize,
) -> *const TtRect {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    // the caret's marker is drawn only in the active row
    let active = row == r.rows.active && r.rows.across().is_none();
    r.rects = editing::shapes::markers(&r.rows.rows[row].editor.model)
        .into_iter()
        .map(|m| r.rect(row, m.rect, m.selected && active))
        .collect();
    // SAFETY: a writable count (above)
    unsafe { *count = r.rects.len() };
    r.rects.as_ptr()
}

/// The boxes of a row's selection (across rows, its part); `*count` gets their number.
///
/// # Safety
/// `rows` is live; `row` is below `tt_rows_count`; `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_selection(
    rows: *mut TtRows,
    row: usize,
    count: *mut usize,
) -> *const TtRect {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    // a row keeps its selection when the caret leaves it, but shows only the active row's and a selection across rows
    let shown = row == r.rows.active
        || r.rows
            .across_range()
            .is_some_and(|(s, e)| (s.row..=e.row).contains(&row));
    r.rects = if shown {
        editing::shapes::selection_boxes(&r.rows.rows[row].editor.model)
            .into_iter()
            .map(|b| r.rect(row, b, false))
            .collect()
    } else {
        Vec::new()
    };
    // SAFETY: a writable count (above)
    unsafe { *count = r.rects.len() };
    r.rects.as_ptr()
}

/// A key that is not a character.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_key(rows: *mut TtRows, key: TtKey, m: TtModifiers) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let key = match key {
        TtKey::Left => Key::Left,
        TtKey::Right => Key::Right,
        TtKey::Up => Key::Up,
        TtKey::Down => Key::Down,
        TtKey::Home => Key::Home,
        TtKey::End => Key::End,
        TtKey::Tab => Key::Tab,
        TtKey::Backspace => Key::Backspace,
        TtKey::Delete => Key::Delete,
        TtKey::Enter => Key::Enter,
        TtKey::Escape => Key::Escape,
    };
    r.rows.key(key, modifiers(m));
    r.sync();
}

/// A key that types a character (a Unicode scalar value), as the keyboard gave it: shortcuts (Ctrl+Z, Ctrl+A,
/// Ctrl+G), the input judgment and the shortcuts work on it. Not a scalar value: nothing happens.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_char(rows: *mut TtRows, c: u32, m: TtModifiers) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    if let Some(c) = char::from_u32(c) {
        r.rows.key(Key::Char(c), modifiers(m));
        r.sync();
    }
}

/// Text an input method committed (UTF-8): typed as it is, one undo step.
///
/// # Safety
/// `rows` is live; `text` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_commit(rows: *mut TtRows, text: *const c_char) {
    // SAFETY: live; NUL-terminated (above)
    let (r, text) = unsafe { (live(rows), text_of(text).unwrap_or_default()) };
    r.rows.commit_text(&text);
    r.sync();
}

/// A style button on the selection; `color` (UTF-8, null: none) for the two colours. True when it changed something.
///
/// # Safety
/// `rows` is live; `color` is null or a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_style(
    rows: *mut TtRows,
    style: TtSelectionStyle,
    color: *const c_char,
) -> bool {
    use editing::styling::SelectionStyle;
    // SAFETY: live; null or NUL-terminated (above)
    let (r, color) = unsafe { (live(rows), text_of(color)) };
    let style = match style {
        TtSelectionStyle::Bold => SelectionStyle::Bold,
        TtSelectionStyle::Italic => SelectionStyle::Italic,
        TtSelectionStyle::Color => SelectionStyle::Color(color),
        TtSelectionStyle::Background => SelectionStyle::Background(color),
    };
    let changed = r.rows.style(style);
    r.sync();
    changed
}

/// Back one step (`redo`: forward one); false when there is none.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_undo(rows: *mut TtRows, redo: bool) -> bool {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let done = if redo { r.rows.redo() } else { r.rows.undo() };
    r.sync();
    done
}

/// The rows' LaTeX as one formula (several rows in `aligned`); free with `tt_string_free`.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_latex(rows: *mut TtRows) -> *mut c_char {
    // SAFETY: live (above)
    c_string(&unsafe { live(rows) }.rows.latex()).into_raw()
}

/// Typing as `input` says, in every row.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_set_input(rows: *mut TtRows, input: TtInputSwitches) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let s = &mut r.rows.settings;
    s.judgment.escapes = input.escapes;
    s.judgment.upright = input.upright;
    s.auto_exit_superscript = input.exit_superscript;
    s.auto_exit_subscript = input.exit_subscript;
    s.auto_exit_accent = input.exit_accent;
    s.auto_exit_wrapper = input.exit_font_command;
    r.rows.apply_settings();
    r.sync();
}

/// Whether the caret types a command (the LaTeX box is open).
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_typing_command(rows: *mut TtRows) -> bool {
    // SAFETY: live (above)
    unsafe { live(rows) }.rows.active_editor().model.mode() == editing::model::Mode::Latex
}

/// A mouse press at (x, y): one click places the caret (Shift: the selection grows to the point, across rows too), two
/// select the item there, three the slot there; a press on a selection starts dragging it. The button is held until
/// `tt_rows_release`.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_press(rows: *mut TtRows, x: f64, y: f64, count: u32, shift: bool) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    r.rows.press(x, y, count, shift);
    r.sync();
}

/// The mouse moved to (x, y) with the button held (`inside`: within the area's visible part; outside a dragged
/// selection has no place to go).
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_drag(rows: *mut TtRows, x: f64, y: f64, inside: bool) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    if inside {
        r.rows.drag(x, y);
    } else {
        r.rows.drag_outside();
    }
    r.sync();
}

/// The press at (x, y) was held long enough (200 ms): a selection pressed starts its drag there.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_hold(rows: *mut TtRows, x: f64, y: f64) {
    // SAFETY: live (above)
    unsafe { live(rows) }.rows.hold(x, y);
}

/// The button let go at (x, y) (`copy`: Ctrl held; `inside`: within the area's visible part, else nothing is dropped).
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_release(
    rows: *mut TtRows,
    x: f64,
    y: f64,
    copy: bool,
    inside: bool,
) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    if !inside {
        r.rows.cancel_drag();
    }
    r.rows.release(x, y, copy);
    r.sync();
}

/// Esc or the right button during a drag: it ends, nothing dropped.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_cancel_drag(rows: *mut TtRows) {
    // SAFETY: live (above)
    unsafe { live(rows) }.rows.cancel_drag();
}

/// Whether a selection is being dragged.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_dragging(rows: *mut TtRows) -> bool {
    // SAFETY: live (above)
    unsafe { live(rows) }.rows.dragging()
}

/// Where a dragged selection would drop: its row into `*row` and the caret there into `*caret`; false when nowhere.
///
/// # Safety
/// `rows` is live; `row` and `caret` point to writable values.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_drop_caret(
    rows: *mut TtRows,
    row: *mut usize,
    caret: *mut TtCaret,
) -> bool {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let Some(target) = r.rows.drop_target() else {
        return false;
    };
    let model = &r.rows.rows[target.row].editor.model;
    let Some(stop) = model
        .geometry
        .as_ref()
        .and_then(|g| g.stops.get(target.offset)?.as_ref())
    else {
        return false;
    };
    let px = r.rows.px_per_sp();
    // SAFETY: writable values (above)
    unsafe {
        *row = target.row;
        *caret = TtCaret {
            x: r.frames[target.row].shifted(stop.x * px, false),
            top: stop.top * px,
            bottom: stop.bottom * px,
            scale: stop.scale,
            left: false,
            line: false,
            line_x0: 0.0,
            line_x1: 0.0,
        };
    }
    true
}

/// The candidates showing (none: `*count` is 0).
///
/// # Safety
/// `rows` is live; `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_candidates(
    rows: *mut TtRows,
    count: *mut usize,
) -> *const TtCandidate {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let mut texts = Vec::new();
    let mut cells = Vec::new();
    if let Some((list, current, page)) = r.rows.active_editor().candidates() {
        for (i, c) in list.iter().enumerate() {
            texts.push(c_string(&c.command));
            texts.push(c_string(&c.preview));
            let number = if (page..page + 9).contains(&i) {
                (i - page + 1) as u32
            } else {
                0
            };
            cells.push((number, i == current));
        }
    }
    r.texts = texts;
    r.candidates = cells
        .iter()
        .enumerate()
        .map(|(i, &(number, current))| TtCandidate {
            command: r.texts[2 * i].as_ptr(),
            preview: r.texts[2 * i + 1].as_ptr(),
            number,
            current,
        })
        .collect();
    // SAFETY: a writable count (above)
    unsafe { *count = r.candidates.len() };
    r.candidates.as_ptr()
}

/// A click on a candidate (its place in `tt_rows_candidates`): it is accepted.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_pick_candidate(rows: *mut TtRows, index: usize) {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    r.rows.edit(|e| e.pick_candidate(index));
    r.sync();
}

fn copied(r: &mut TtRows, c: editing::rows::Copied) -> TtCopied {
    r.copied = [Some(c.text), c.latex, c.mathml, c.rows]
        .into_iter()
        .map(|t| t.map(|t| c_string(&t)))
        .collect();
    let at = |i: usize| r.copied[i].as_ref().map_or(ptr::null(), |t| t.as_ptr());
    TtCopied {
        text: at(0),
        latex: at(1),
        mathml: at(2),
        rows: at(3),
    }
}

/// Copy (`cut`: then delete) the selection, nothing selected: the active row's whole formula.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_copy(rows: *mut TtRows, cut: bool) -> TtCopied {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let c = if cut { r.rows.cut() } else { r.rows.copy() };
    r.sync();
    copied(r, c)
}

/// Every row copied, whatever is selected (the main window's Copy).
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_copy_all(rows: *mut TtRows) -> TtCopied {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let c = r.rows.copy_all();
    copied(r, c)
}

/// A paste of what the clipboard offers (UTF-8, null: not offered): rows, LaTeX, text.
///
/// # Safety
/// `rows` is live; the texts are null or NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_paste(
    rows: *mut TtRows,
    rows_json: *const c_char,
    latex: *const c_char,
    text: *const c_char,
) {
    // SAFETY: live; null or NUL-terminated (above)
    let (r, json, latex, text) = unsafe {
        (
            live(rows),
            text_of(rows_json),
            text_of(latex),
            text_of(text),
        )
    };
    r.rows.paste(Pasted {
        rows: json.as_deref(),
        latex: latex.as_deref(),
        text: text.as_deref(),
    });
    r.sync();
}

/// A catalogue row inserted at the selection (a toolbar button, the matrix picker): one step; false when nothing
/// changed.
///
/// # Safety
/// `rows` is live.
pub(super) unsafe fn insert_row(rows: *mut TtRows, row: &typeset::commands::CatalogueRow) -> bool {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let inserted = r.rows.edit(|e| e.insert_command(row));
    r.sync();
    inserted
}

/// The style for what is typed next (the formatting buttons): bold, italic, and the text and background colours
/// (UTF-8 #rrggbb, null: none). It goes with the caret from row to row.
///
/// # Safety
/// `rows` is live; the colours are null or NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_set_typing_style(
    rows: *mut TtRows,
    bold: bool,
    italic: bool,
    color: *const c_char,
    background: *const c_char,
) {
    // SAFETY: live; null or NUL-terminated (above)
    let (r, color, background) = unsafe { (live(rows), text_of(color), text_of(background)) };
    let style = editing::styling::TypingStyle {
        bold,
        italic: italic.then_some(true),
        color,
        background_color: background,
    };
    let any = style != editing::styling::TypingStyle::default();
    r.rows.set_typing_style(any.then_some(style));
}

/// Whether there is a step to undo (`redo`: to redo).
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_can_undo(rows: *mut TtRows, redo: bool) -> bool {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    if redo {
        r.rows.can_redo()
    } else {
        r.rows.can_undo()
    }
}

/// Whether something is selected (the style buttons then apply to it; else they set what is typed next).
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_has_selection(rows: *mut TtRows) -> bool {
    // SAFETY: live (above)
    let r = unsafe { live(rows) };
    let m = &r.rows.active_editor().model;
    r.rows.across().is_some() || !(m.selection_is_collapsed() || m.selection_is_placeholder())
}
