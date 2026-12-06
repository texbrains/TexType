//! The C interface the windows call (ui/window, C++ on Qt): a formula laid out by the engine as the list of things to
//! draw (core/typeset's view), and the glyph outlines it names. cbindgen writes the header from this file
//! (app/cbindgen.toml) when CMake builds the windows. Called on the windows' main thread only (the engine keeps its
//! fonts per thread).
//!
//! Memory: a view belongs to the caller until `tt_view_free`; the strings and items it hands out live as long as the
//! view. An outline's commands live as long as the process. An error string is freed with `tt_string_free`.

use crate::render::measure_installed_fonts;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::ptr;
use typeset::render::{layout_view, ChineseFont, EngineSvgOptions, LetterFont};
use typeset::view::{outline_commands, Item, OutlineId, PathCommand, View};

/// The letter font of a formula.
#[repr(C)]
#[derive(Clone, Copy)]
pub enum TtLetter {
    /// Computer Modern
    Cm,
    /// newtx (Times)
    Times,
}

/// How a formula is laid out.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtViewOptions {
    /// display style (else in-line)
    pub display: bool,
    /// the size of the formula's text, px (LaTeX's 10pt is scaled to it)
    pub font_size_px: f64,
    pub letter: TtLetter,
}

/// How far a formula's drawing reaches from its reference point (the left end of its baseline), px.
#[repr(C)]
pub struct TtExtent {
    pub left: f64,
    pub right: f64,
    pub ascent: f64,
    pub descent: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub enum TtItemKind {
    /// a filled rectangle: top-left corner (x, y), size (a, b)
    Rule,
    /// a glyph outline (`outline`): origin (x, y), font units times a (y up in the outline)
    Glyph,
    /// a character in a system font: baseline origin (x, y), size a px, `family`, `italic`, `bold`, `text`
    Text,
    /// a contour oval: centre (x, y), radii (a, b), stroke width c
    Oval,
}

/// One thing to draw, px, y down from the baseline. `color` is a CSS colour or null (the formula's colour).
#[repr(C)]
pub struct TtItem {
    pub kind: TtItemKind,
    pub x: f64,
    pub y: f64,
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub outline: u32,
    pub italic: bool,
    pub bold: bool,
    pub family: *const c_char,
    pub text: *const c_char,
    pub color: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub enum TtVerb {
    /// to (x1, y1)
    Move,
    /// to (x1, y1)
    Line,
    /// controls (x1, y1), (x2, y2), to (x3, y3)
    Cubic,
    /// control (x1, y1), to (x2, y2)
    Quad,
    Close,
}

/// One step of an outline, font units, y up.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtPathCommand {
    pub verb: TtVerb,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub x3: f64,
    pub y3: f64,
}

/// A laid-out formula (opaque to C).
pub struct TtView {
    extent: TtExtent,
    items: Vec<TtItem>,
    /// the strings the items point into
    _strings: Vec<CString>,
}

thread_local! {
    static OUTLINES: RefCell<HashMap<u32, Box<[TtPathCommand]>>> = RefCell::new(HashMap::new());
}

fn c_string(text: &str) -> CString {
    // the engine's strings hold no NUL; one would end the text early in C
    CString::new(text.replace('\0', "")).expect("no NUL is left")
}

fn engine_options(display: bool, font_size_px: f64, letter: TtLetter) -> EngineSvgOptions {
    EngineSvgOptions {
        display_mode: display,
        font_size_px,
        letter: match letter {
            TtLetter::Cm => LetterFont::Katex,
            TtLetter::Times => LetterFont::Times,
        },
        chinese: ChineseFont::System,
        ..EngineSvgOptions::default()
    }
}

fn view(latex: &str, options: TtViewOptions) -> Result<TtView, String> {
    measure_installed_fonts();
    let view = layout_view(
        latex,
        &engine_options(options.display, options.font_size_px, options.letter),
    )?;
    Ok(tt_view_of(&view))
}

fn tt_view_of(view: &View) -> TtView {
    let mut strings = Vec::new();
    let mut keep = |text: Option<&str>| -> *const c_char {
        match text {
            Some(text) => {
                let s = c_string(text);
                let p = s.as_ptr();
                strings.push(s);
                p
            }
            None => ptr::null(),
        }
    };
    let blank = |kind: TtItemKind| TtItem {
        kind,
        x: 0.0,
        y: 0.0,
        a: 0.0,
        b: 0.0,
        c: 0.0,
        outline: 0,
        italic: false,
        bold: false,
        family: ptr::null(),
        text: ptr::null(),
        color: ptr::null(),
    };
    let mut items = Vec::with_capacity(view.items.len());
    for item in &view.items {
        items.push(match item {
            Item::Rule {
                x,
                y,
                width,
                height,
                color,
            } => TtItem {
                x: *x,
                y: *y,
                a: *width,
                b: *height,
                color: keep(color.as_deref()),
                ..blank(TtItemKind::Rule)
            },
            Item::Glyph {
                outline,
                x,
                y,
                scale,
                color,
            } => TtItem {
                x: *x,
                y: *y,
                a: *scale,
                outline: outline.0,
                color: keep(color.as_deref()),
                ..blank(TtItemKind::Glyph)
            },
            Item::Text {
                family,
                italic,
                bold,
                text,
                x,
                y,
                size,
                color,
            } => TtItem {
                x: *x,
                y: *y,
                a: *size,
                italic: *italic,
                bold: *bold,
                family: keep(Some(family)),
                text: keep(Some(text)),
                color: keep(color.as_deref()),
                ..blank(TtItemKind::Text)
            },
            Item::Oval {
                cx,
                cy,
                rx,
                ry,
                stroke,
                color,
            } => TtItem {
                x: *cx,
                y: *cy,
                a: *rx,
                b: *ry,
                c: *stroke,
                color: keep(Some(color)),
                ..blank(TtItemKind::Oval)
            },
        });
    }
    TtView {
        extent: TtExtent {
            left: view.left,
            right: view.right,
            ascent: view.ascent,
            descent: view.descent,
        },
        items,
        _strings: strings,
    }
}

/// Lays out `latex` (UTF-8). On success a view to free with `tt_view_free`; on failure null, and `*error` (when
/// `error` is not null) the engine's message, to free with `tt_string_free`.
///
/// # Safety
/// `latex` is a NUL-terminated string; `error` is null or points to a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn tt_view_new(
    latex: *const c_char,
    options: TtViewOptions,
    error: *mut *mut c_char,
) -> *mut TtView {
    // SAFETY: the caller hands a NUL-terminated string (above)
    let latex = unsafe { CStr::from_ptr(latex) }.to_string_lossy();
    match view(&latex, options) {
        Ok(view) => Box::into_raw(Box::new(view)),
        Err(message) => {
            if !error.is_null() {
                // SAFETY: the caller hands a writable pointer (above)
                unsafe { *error = c_string(&message).into_raw() };
            }
            ptr::null_mut()
        }
    }
}

/// Frees a view from `tt_view_new` (null is allowed).
///
/// # Safety
/// `view` came from `tt_view_new` and is not used after.
#[no_mangle]
pub unsafe extern "C" fn tt_view_free(view: *mut TtView) {
    if !view.is_null() {
        // SAFETY: made by Box::into_raw in tt_view_new, freed once (above)
        drop(unsafe { Box::from_raw(view) });
    }
}

/// How far the view's drawing reaches.
///
/// # Safety
/// `view` is a live view from `tt_view_new`.
#[no_mangle]
pub unsafe extern "C" fn tt_view_extent(view: *const TtView) -> TtExtent {
    // SAFETY: a live view (above)
    let view = unsafe { &*view };
    TtExtent { ..view.extent }
}

/// The view's items in drawing order; `*count` gets their number.
///
/// # Safety
/// `view` is a live view from `tt_view_new`; `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_view_items(view: *const TtView, count: *mut usize) -> *const TtItem {
    // SAFETY: a live view and a writable count (above)
    unsafe {
        *count = (*view).items.len();
        (*view).items.as_ptr()
    }
}

/// The commands of the outline `id` (from a glyph item); `*count` gets their number. Null for an outline that cannot
/// be read (then `*count` is 0).
///
/// # Safety
/// `count` points to a writable size; `id` came from an item of a view of this process.
#[no_mangle]
pub unsafe extern "C" fn tt_outline(id: u32, count: *mut usize) -> *const TtPathCommand {
    let found = OUTLINES.with(|outlines| {
        let mut outlines = outlines.borrow_mut();
        if let Some(commands) = outlines.get(&id) {
            return Some((commands.as_ptr(), commands.len()));
        }
        let commands: Box<[TtPathCommand]> = outline_commands(OutlineId(id))
            .ok()?
            .iter()
            .map(|c| {
                let step = |verb, p: [f64; 6]| TtPathCommand {
                    verb,
                    x1: p[0],
                    y1: p[1],
                    x2: p[2],
                    y2: p[3],
                    x3: p[4],
                    y3: p[5],
                };
                match *c {
                    PathCommand::Move(x, y) => step(TtVerb::Move, [x, y, 0.0, 0.0, 0.0, 0.0]),
                    PathCommand::Line(x, y) => step(TtVerb::Line, [x, y, 0.0, 0.0, 0.0, 0.0]),
                    PathCommand::Cubic(a, b, c, d, e, f) => step(TtVerb::Cubic, [a, b, c, d, e, f]),
                    PathCommand::Quad(a, b, c, d) => step(TtVerb::Quad, [a, b, c, d, 0.0, 0.0]),
                    PathCommand::Close => step(TtVerb::Close, [0.0; 6]),
                }
            })
            .collect();
        // a boxed slice does not move when the map grows
        let found = (commands.as_ptr(), commands.len());
        outlines.insert(id, commands);
        Some(found)
    });
    let (pointer, length) = found.unwrap_or((ptr::null(), 0));
    // SAFETY: a writable count (above)
    unsafe { *count = length };
    pointer
}

/// Frees an error string from this interface (null is allowed).
///
/// # Safety
/// `text` came from this interface and is not used after.
#[no_mangle]
pub unsafe extern "C" fn tt_string_free(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: made by CString::into_raw here, freed once (above)
        drop(unsafe { CString::from_raw(text) });
    }
}

// ------------------------------------------------------------------ the editor --

/// How an editor's formula is laid out and where it is drawn.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtEditorOptions {
    pub display: bool,
    pub font_size_px: f64,
    pub letter: TtLetter,
    /// device pixels per logical pixel (clicks are counted in device pixels, as AxMath counts them)
    pub device_pixel_ratio: f64,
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

/// What a key asks of the host (its rows are the host's).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TtHostAction {
    None,
    /// Enter outside cases: split the formula's row at the caret
    SplitRow,
    /// & at the top level when rows are written as align: the row's alignment marker
    AlignmentMarker,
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

/// A formula being edited (opaque to C).
pub struct TtEditor {
    editor: editing::editor::Editor,
    options: TtEditorOptions,
    view: TtView,
    markers: Vec<TtRect>,
    selection: Vec<TtRect>,
    candidates: Vec<TtCandidate>,
    candidate_texts: Vec<CString>,
}

const TEN_PT: f64 = 10.0 * 65536.0;

impl TtEditor {
    fn px(&self) -> f64 {
        self.options.font_size_px / TEN_PT
    }

    /// The drawing after an edit or a move (the editor lays the formula out itself).
    fn sync(&mut self) {
        self.view = tt_view_of(self.editor.model.view.as_ref().expect("laid out"));
    }

    /// Where the formula is drawn for a click: its reference point at (0, 0), its row its drawn box.
    fn frame(&self) -> editing::pointer::Frame {
        let px = self.px();
        let g = self.editor.model.geometry.as_ref().expect("laid out");
        editing::pointer::Frame {
            left: 0.0,
            baseline_top: 0.0,
            px_per_sp: px,
            band_top: -g.height * px,
            band_bottom: g.depth * px,
            scale: self.options.device_pixel_ratio,
            font_px: self.options.font_size_px,
        }
    }

    fn rect(&self, r: typeset::geometry::Rect, selected: bool) -> TtRect {
        let px = self.px();
        TtRect {
            x0: r.x0 * px,
            y0: r.y0 * px,
            x1: r.x1 * px,
            y1: r.y1 * px,
            selected,
        }
    }
}

fn editor(latex: &str, options: TtEditorOptions) -> Result<TtEditor, String> {
    measure_installed_fonts();
    let o = options;
    let editor = editing::editor::Editor::from_latex(
        latex,
        engine_options(o.display, o.font_size_px, o.letter),
    )?;
    let mut e = TtEditor {
        editor,
        options,
        view: tt_view_of(&View {
            left: 0.0,
            right: 0.0,
            ascent: 0.0,
            descent: 0.0,
            items: Vec::new(),
            missing: Vec::new(),
        }),
        markers: Vec::new(),
        selection: Vec::new(),
        candidates: Vec::new(),
        candidate_texts: Vec::new(),
    };
    e.sync();
    Ok(e)
}

fn modifiers(m: TtModifiers) -> editing::editor::Modifiers {
    editing::editor::Modifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
    }
}

fn host_action(a: Option<editing::editor::HostAction>) -> TtHostAction {
    match a {
        None => TtHostAction::None,
        Some(editing::editor::HostAction::SplitRow) => TtHostAction::SplitRow,
        Some(editing::editor::HostAction::AlignmentMarker) => TtHostAction::AlignmentMarker,
    }
}

/// A formula to edit (UTF-8 LaTeX), laid out; null on failure with `*error` as in `tt_view_new`.
///
/// # Safety
/// `latex` is a NUL-terminated string; `error` is null or points to a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_new(
    latex: *const c_char,
    options: TtEditorOptions,
    error: *mut *mut c_char,
) -> *mut TtEditor {
    // SAFETY: the caller hands a NUL-terminated string (above)
    let latex = unsafe { CStr::from_ptr(latex) }.to_string_lossy();
    match editor(&latex, options) {
        Ok(e) => Box::into_raw(Box::new(e)),
        Err(message) => {
            if !error.is_null() {
                // SAFETY: the caller hands a writable pointer (above)
                unsafe { *error = c_string(&message).into_raw() };
            }
            ptr::null_mut()
        }
    }
}

/// Frees an editor from `tt_editor_new` (null is allowed).
///
/// # Safety
/// `editor` came from `tt_editor_new` and is not used after.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_free(editor: *mut TtEditor) {
    if !editor.is_null() {
        // SAFETY: made by Box::into_raw in tt_editor_new, freed once (above)
        drop(unsafe { Box::from_raw(editor) });
    }
}

/// What the editor's formula draws (placeholders left out: their markers are `tt_editor_markers`); valid until the
/// formula changes.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_view(editor: *const TtEditor) -> *const TtView {
    // SAFETY: a live editor (above)
    unsafe { &(*editor).view }
}

/// A key that is not a character: moves (Shift selects), Tab, Backspace, Delete, Enter, Escape.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_key(
    editor: *mut TtEditor,
    key: TtKey,
    m: TtModifiers,
) -> TtHostAction {
    use editing::editor::Key;
    // SAFETY: a live editor (above)
    let e = unsafe { &mut *editor };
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
    let action = e.editor.key(key, modifiers(m));
    e.sync();
    host_action(action)
}

/// A key that types a character (a Unicode scalar value), as the keyboard gave it: shortcuts, the input judgment and
/// Ctrl+Z/Ctrl+Y work on it. Not a scalar value: nothing happens.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_char(
    editor: *mut TtEditor,
    c: u32,
    m: TtModifiers,
) -> TtHostAction {
    // SAFETY: a live editor (above)
    let e = unsafe { &mut *editor };
    let Some(c) = char::from_u32(c) else {
        return TtHostAction::None;
    };
    let action = e.editor.key(editing::editor::Key::Char(c), modifiers(m));
    e.sync();
    host_action(action)
}

/// Text an input method committed (UTF-8): typed as it is, one undo step.
///
/// # Safety
/// `editor` is a live editor; `text` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_commit(editor: *mut TtEditor, text: *const c_char) {
    // SAFETY: a live editor and a NUL-terminated string (above)
    let (e, text) = unsafe { (&mut *editor, CStr::from_ptr(text)) };
    e.editor.commit_text(&text.to_string_lossy());
    e.sync();
}

/// A style button on the selection; `color` (UTF-8, null: none) for the two colours. True when it changed something.
///
/// # Safety
/// `editor` is a live editor; `color` is null or a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_style(
    editor: *mut TtEditor,
    style: TtSelectionStyle,
    color: *const c_char,
) -> bool {
    use editing::styling::SelectionStyle;
    // SAFETY: a live editor; color null or NUL-terminated (above)
    let e = unsafe { &mut *editor };
    let color = (!color.is_null()).then(|| {
        unsafe { CStr::from_ptr(color) }
            .to_string_lossy()
            .into_owned()
    });
    let style = match style {
        TtSelectionStyle::Bold => SelectionStyle::Bold,
        TtSelectionStyle::Italic => SelectionStyle::Italic,
        TtSelectionStyle::Color => SelectionStyle::Color(color),
        TtSelectionStyle::Background => SelectionStyle::Background(color),
    };
    let changed = e.editor.style_selection(style);
    e.sync();
    changed
}

/// The formula's LaTeX (free with `tt_string_free`).
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_latex(editor: *const TtEditor) -> *mut c_char {
    // SAFETY: a live editor (above)
    c_string(&unsafe { &*editor }.editor.model.latex()).into_raw()
}

/// Whether the caret types a command (the LaTeX box is open).
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_typing_command(editor: *const TtEditor) -> bool {
    // SAFETY: a live editor (above)
    unsafe { &*editor }.editor.model.mode == editing::model::Mode::Latex
}

/// A mouse press at (x, y), px from the formula's reference point: one click places the caret (Shift: the selection
/// grows to the point), two select the item there, three the slot there. The button is held until `tt_editor_release`.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_press(
    editor: *mut TtEditor,
    x: f64,
    y: f64,
    count: u32,
    shift: bool,
) {
    // SAFETY: a live editor (above)
    let e = unsafe { &mut *editor };
    let frame = e.frame();
    e.editor.press(&frame, x, y, count, shift);
    e.sync();
}

/// The mouse moved to (x, y) with the button held: the selection runs from the press to the stop there.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_drag(editor: *mut TtEditor, x: f64, y: f64) {
    // SAFETY: a live editor (above)
    let e = unsafe { &mut *editor };
    let frame = e.frame();
    e.editor.drag(&frame, x, y);
    e.sync();
}

/// The button was let go.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_release(editor: *mut TtEditor) {
    // SAFETY: a live editor (above)
    unsafe { (*editor).editor.release() };
}

/// The caret into `*caret`; false when none is shown (a range is selected).
///
/// # Safety
/// `editor` is a live editor; `caret` points to a writable TtCaret.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_caret(editor: *const TtEditor, caret: *mut TtCaret) -> bool {
    // SAFETY: a live editor (above)
    let e = unsafe { &*editor };
    let Some(c) = editing::shapes::caret(&e.editor.model) else {
        return false;
    };
    let px = e.px();
    let (x0, x1) = c.line.unwrap_or((0.0, 0.0));
    // SAFETY: a writable TtCaret (above)
    unsafe {
        *caret = TtCaret {
            x: c.x * px,
            top: c.top * px,
            bottom: c.bottom * px,
            scale: c.scale,
            left: c.left,
            line: c.line.is_some(),
            line_x0: x0 * px,
            line_x1: x1 * px,
        };
    }
    true
}

/// The empty slots' markers; `*count` gets their number. Valid until the next call.
///
/// # Safety
/// `editor` is a live editor; `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_markers(
    editor: *mut TtEditor,
    count: *mut usize,
) -> *const TtRect {
    // SAFETY: a live editor and a writable count (above)
    let e = unsafe { &mut *editor };
    e.markers = editing::shapes::markers(&e.editor.model)
        .into_iter()
        .map(|m| e.rect(m.rect, m.selected))
        .collect();
    unsafe { *count = e.markers.len() };
    e.markers.as_ptr()
}

/// The boxes of the selection; `*count` gets their number. Valid until the next call.
///
/// # Safety
/// `editor` is a live editor; `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_selection(
    editor: *mut TtEditor,
    count: *mut usize,
) -> *const TtRect {
    // SAFETY: a live editor and a writable count (above)
    let e = unsafe { &mut *editor };
    e.selection = editing::shapes::selection_boxes(&e.editor.model)
        .into_iter()
        .map(|r| e.rect(r, false))
        .collect();
    unsafe { *count = e.selection.len() };
    e.selection.as_ptr()
}

/// The drawn box of the editor's formula, px: room for every caret and marker (left 0).
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_extent(editor: *const TtEditor) -> TtExtent {
    // SAFETY: a live editor (above)
    let e = unsafe { &*editor };
    let g = e.editor.model.geometry.as_ref().expect("laid out");
    let px = e.px();
    TtExtent {
        left: e.view.extent.left,
        right: e.view.extent.right.max((g.width + g.right) * px),
        ascent: e.view.extent.ascent.max(g.height * px),
        descent: e.view.extent.descent.max(g.depth * px),
    }
}

/// The candidates showing (none: `*count` is 0); valid until the next call.
///
/// # Safety
/// `editor` is a live editor; `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_candidates(
    editor: *mut TtEditor,
    count: *mut usize,
) -> *const TtCandidate {
    // SAFETY: a live editor and a writable count (above)
    let e = unsafe { &mut *editor };
    let (texts, rows): (Vec<CString>, Vec<(u32, bool)>) = match e.editor.candidates() {
        None => (Vec::new(), Vec::new()),
        Some((list, current, page)) => {
            let mut texts = Vec::new();
            let mut rows = Vec::new();
            for (i, c) in list.iter().enumerate() {
                texts.push(c_string(&c.command));
                texts.push(c_string(&c.preview));
                let number = if (page..page + 9).contains(&i) {
                    (i - page + 1) as u32
                } else {
                    0
                };
                rows.push((number, i == current));
            }
            (texts, rows)
        }
    };
    e.candidate_texts = texts;
    e.candidates = rows
        .iter()
        .enumerate()
        .map(|(i, &(number, current))| TtCandidate {
            command: e.candidate_texts[2 * i].as_ptr(),
            preview: e.candidate_texts[2 * i + 1].as_ptr(),
            number,
            current,
        })
        .collect();
    // SAFETY: a writable count (above)
    unsafe { *count = e.candidates.len() };
    e.candidates.as_ptr()
}

/// A click on a candidate (its place in `tt_editor_candidates`): it is accepted.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_pick_candidate(editor: *mut TtEditor, index: usize) {
    // SAFETY: a live editor (above)
    let e = unsafe { &mut *editor };
    e.editor.pick_candidate(index);
    e.sync();
}
