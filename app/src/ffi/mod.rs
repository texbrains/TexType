//! The C interface the windows call (ui/window, C++ on Qt): a formula laid out by the engine as the list of things to
//! draw (core/typeset's view), the glyph outlines it names, and the formula rows being edited (`rows`). cbindgen writes the header from this file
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

pub(crate) fn c_string(text: &str) -> CString {
    // the engine's strings hold no NUL; one would end the text early in C
    CString::new(text.replace('\0', "")).expect("no NUL is left")
}

pub(crate) fn engine_options(
    display: bool,
    font_size_px: f64,
    letter: TtLetter,
) -> EngineSvgOptions {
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

pub(crate) fn tt_view_of(view: &View) -> TtView {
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
                ..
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

#[cfg(windows)]
mod install;
mod program;
mod recognition;
mod rows;
mod source;
mod toolbar;
mod window_settings;
#[cfg(windows)]
pub use install::*;
pub use program::*;
pub use recognition::*;
pub use rows::*;
pub use source::*;
pub use toolbar::*;
pub use window_settings::*;
