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

/// A key the editor moves with.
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
    model: editing::Model,
    options: TtEditorOptions,
    view: TtView,
    /// the stop a mouse press anchored at, while the button is held
    pressed: Option<usize>,
    markers: Vec<TtRect>,
    selection: Vec<TtRect>,
}

const TEN_PT: f64 = 10.0 * 65536.0;

impl TtEditor {
    fn px(&self) -> f64 {
        self.options.font_size_px / TEN_PT
    }

    fn lay_out(&mut self) -> Result<(), String> {
        let o = self.options;
        self.model
            .lay_out(&engine_options(o.display, o.font_size_px, o.letter))?;
        self.view = tt_view_of(self.model.view.as_ref().expect("laid out"));
        Ok(())
    }

    /// Where the formula is drawn for a click: its reference point at (0, 0), its row its drawn box.
    fn frame(&self) -> editing::pointer::Frame {
        let px = self.px();
        let g = self.model.geometry.as_ref().expect("laid out");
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
    let model = editing::Model::from_latex(latex, editing::structures::FractionOrder::default())?;
    let mut editor = TtEditor {
        model,
        options,
        view: tt_view_of(&View {
            left: 0.0,
            right: 0.0,
            ascent: 0.0,
            descent: 0.0,
            items: Vec::new(),
            missing: Vec::new(),
        }),
        pressed: None,
        markers: Vec::new(),
        selection: Vec::new(),
    };
    editor.lay_out()?;
    // the caret at the formula's end, as an opened formula has it
    let stops = editing::stops::allowed_stops(&editor.model);
    if let Some(&last) = stops.last() {
        editing::navigation::go_to_stop(&mut editor.model, last);
    }
    Ok(editor)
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

/// A key: Left/Right (Shift: the selection grows), Up/Down (Shift too), Home/End, Tab (Shift: back). True when the
/// caret or the selection changed.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_key(editor: *mut TtEditor, key: TtKey, shift: bool) -> bool {
    use editing::navigation::{move_horizontal, move_to_slot_edge, tab, vertical, Direction};
    // SAFETY: a live editor (above)
    let e = unsafe { &mut *editor };
    let m = &mut e.model;
    let before = (m.anchor(), m.position(), m.caret_level());
    let dir = |forward: bool| {
        if forward {
            Direction::Forward
        } else {
            Direction::Back
        }
    };
    match key {
        TtKey::Left | TtKey::Right => {
            let d = dir(matches!(key, TtKey::Right));
            if shift {
                editing::selection::extend(m, d);
            } else {
                move_horizontal(m, d);
            }
        }
        TtKey::Up | TtKey::Down => {
            vertical(m, dir(matches!(key, TtKey::Down)), shift);
        }
        TtKey::Home | TtKey::End => {
            move_to_slot_edge(m, dir(matches!(key, TtKey::End)), true);
        }
        TtKey::Tab => {
            tab(m, dir(!shift), &mut |_| false);
        }
    }
    (m.anchor(), m.position(), m.caret_level()) != before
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
    let Some(stop) = editing::pointer::hit_test(&e.model, &frame, x, y) else {
        return;
    };
    match count {
        1 if shift => {
            editing::selection::extend_to(&mut e.model, stop);
        }
        1 => {
            editing::navigation::go_to_stop(&mut e.model, stop);
            e.pressed = Some(stop);
        }
        2 => {
            if let Some(item) = editing::pointer::item_at(&e.model, frame.to_formula(x, y)) {
                editing::selection::select_item(&mut e.model, item);
            }
        }
        _ => {
            editing::selection::select_slot(&mut e.model, stop);
        }
    }
}

/// The mouse moved to (x, y) with the button held: the selection runs from the press to the stop there.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_drag(editor: *mut TtEditor, x: f64, y: f64) {
    // SAFETY: a live editor (above)
    let e = unsafe { &mut *editor };
    let Some(anchor) = e.pressed else { return };
    let frame = e.frame();
    if let Some(stop) = editing::pointer::hit_test(&e.model, &frame, x, y) {
        editing::selection::select(&mut e.model, anchor, stop);
    }
}

/// The button was let go.
///
/// # Safety
/// `editor` is a live editor.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_release(editor: *mut TtEditor) {
    // SAFETY: a live editor (above)
    unsafe { (*editor).pressed = None };
}

/// The caret into `*caret`; false when none is shown (a range is selected).
///
/// # Safety
/// `editor` is a live editor; `caret` points to a writable TtCaret.
#[no_mangle]
pub unsafe extern "C" fn tt_editor_caret(editor: *const TtEditor, caret: *mut TtCaret) -> bool {
    // SAFETY: a live editor (above)
    let e = unsafe { &*editor };
    let Some(c) = editing::shapes::caret(&e.model) else {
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
    e.markers = editing::shapes::markers(&e.model)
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
    e.selection = editing::shapes::selection_boxes(&e.model)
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
    let g = e.model.geometry.as_ref().expect("laid out");
    let px = e.px();
    TtExtent {
        left: e.view.extent.left,
        right: e.view.extent.right.max((g.width + g.right) * px),
        ascent: e.view.extent.ascent.max(g.height * px),
        descent: e.view.extent.descent.max(g.depth * px),
    }
}
