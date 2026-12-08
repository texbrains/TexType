//! The symbol panel's contents for the editor window: its tabs in order, each tab's templates as the window arranges
//! them (resources/symbols/toolbar-tabs.json) with the picture each button draws, and inserting one into the rows; the
//! matrix the right-click menu's picker makes. Made once; what a call hands out lives as long as the process.

use super::c_string;
use super::rows::TtRows;
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::sync::OnceLock;
use typeset::commands::{catalogue, CatalogueRow, Tab};

/// The tabs in their order (the window names them).
const TABS: [&str; 12] = [
    "common",
    "structure",
    "calculus",
    "matrix",
    "relation",
    "operator",
    "set",
    "geometry",
    "greek",
    "arrow",
    "physics",
    "font",
];

/// The pictures buttons draw where they differ from the command's own preview (toolbarGroups.ts).
const PREVIEWS: &[(&str, &str)] = &[
    ("intplain", "\\int"),
    ("int", "\\int_a^b"),
    ("iint-bounds", "\\iint_D^S"),
    ("iiint-bounds", "\\iiint_V^W"),
    ("oint-bounds", "\\oint_C^D"),
    ("lineintegral", "\\int_C"),
    ("iint", "\\iint_D"),
    ("surfaceintegral", "\\iint_S"),
    ("iiint", "\\iiint_V"),
    ("volumeintegral", "\\iiint_V"),
    ("oint", "\\oint_C"),
    ("closed-surface-integral", "\\oiint_S"),
    ("closed-volume-integral", "\\oiiint_V"),
    ("sum", "\\sum_{i=1}^{n}"),
    ("sum-finite", "\\sum_{k=1}^{n}"),
    ("series", "\\sum_{n=0}^{\\infty}"),
    ("prod", "\\prod_{i=1}^{n}"),
    ("prod-finite", "\\prod_{k=1}^{n}"),
    ("productseries", "\\prod_{n=1}^{\\infty}"),
    ("coproduct", "\\coprod_{i=1}^{n}"),
    ("bigcap-limits", "\\bigcap_{i=1}^{n}"),
    ("bigcup-limits", "\\bigcup_{i=1}^{n}"),
    ("bigsqcup-limits", "\\bigsqcup_{i=1}^{n}"),
    ("bigvee-limits", "\\bigvee_{i=1}^{n}"),
    ("bigwedge-limits", "\\bigwedge_{i=1}^{n}"),
    ("bigodot-limits", "\\bigodot_{i=1}^{n}"),
    ("bigoplus-limits", "\\bigoplus_{i=1}^{n}"),
    ("bigotimes-limits", "\\bigotimes_{i=1}^{n}"),
    ("biguplus-limits", "\\biguplus_{i=1}^{n}"),
    ("lim", "\\lim_{x\\to0}"),
    ("lim-infty", "\\lim_{x\\to\\infty}"),
    ("lim-left", "\\lim_{x\\to a^-}"),
    ("lim-right", "\\lim_{x\\to a^+}"),
    ("derivative", "\\frac{\\mathrm{d}}{\\mathrm{d}x}"),
    (
        "secondderivative",
        "\\frac{\\mathrm{d}^{2}}{\\mathrm{d}x^{2}}",
    ),
    ("partialderivative-frac", "\\frac{\\partial}{\\partial x}"),
    ("dd", "\\mathrm{d}"),
    ("partialsecond", "\\frac{\\partial^{2}}{\\partial x^{2}}"),
    (
        "mixedpartial",
        "\\frac{\\partial^{2}}{\\partial x\\partial y}",
    ),
    ("evalbar", "\\left.\\vphantom{F}\\right|_a^b"),
    ("nabla", "\\nabla"),
    ("ln", "\\ln"),
    ("log", "\\log_a"),
    ("exp", "\\exp"),
    ("sin", "\\sin"),
    ("cos", "\\cos"),
    ("tan", "\\tan"),
    ("skewed-fraction", "{}^{a}\\!/\\!{}_{b}"),
    ("cases", "\\begin{cases}a\\\\b\\end{cases}"),
    (
        "cases-three",
        "\\left\\{\\begin{array}{l}a\\\\b\\\\c\\end{array}\\right.",
    ),
    ("overbrace", "\\overbrace{a+b}"),
    ("underbrace", "\\underbrace{a+b}"),
    ("rowvector", "\\begin{bmatrix}a&b\\end{bmatrix}"),
    ("colvector", "\\begin{bmatrix}a\\\\b\\end{bmatrix}"),
    ("det", "\\det"),
    ("trace", "\\operatorname{tr}"),
    ("rank", "\\operatorname{rank}"),
    ("transpose", "A^{\\mathsf{T}}"),
    ("inverse", "A^{-1}"),
    // the products as they are written (a picture of a lone dot or cross says nothing of where it goes)
    ("dotproduct", "a\\cdot b"),
    ("crossproduct", "a\\times b"),
    (
        "matrix-dots",
        "\\begin{bmatrix}a&\\cdots&b\\\\\\vdots&\\ddots&\\vdots\\\\c&\\cdots&d\\end{bmatrix}",
    ),
    (
        "diagonal-matrix",
        "\\begin{bmatrix}a_1&0&\\cdots\\\\0&a_2&\\ddots\\\\\\vdots&\\ddots&a_n\\end{bmatrix}",
    ),
    (
        "augmented-matrix",
        "\\left[\\begin{array}{cc|c}1&0&a\\\\0&1&b\\end{array}\\right]",
    ),
    ("block-matrix", "\\begin{bmatrix}A&B\\\\C&D\\end{bmatrix}"),
];

/// Templates whose card spans two cells: physics expressions too long for one. Every other card is one cell, the
/// matrices' too (decided 2026-12-07).
const WIDE: &[&str] = &[
    "shortcut-pb",
    "commutator",
    "anticommutator",
    "outerproduct",
    "physics-pmqty",
    "physics-bmqty",
    "physics-vmqty",
    "physics-spmqty",
    "physics-sbmqty",
    "physics-vev",
    "matrixelement",
    "expectation-operator",
];

/// A template of the symbol panel: its catalogue id, the picture its button draws (LaTeX), its command (for the
/// tooltip), its Chinese and English names, whether its card spans two cells.
#[repr(C)]
pub struct TtTemplate {
    pub id: *const c_char,
    pub preview: *const c_char,
    pub command: *const c_char,
    pub name: *const c_char,
    pub name_en: *const c_char,
    pub wide: bool,
}

struct Tabs {
    tabs: Vec<Vec<TtTemplate>>,
    _strings: Vec<CString>,
}

// SAFETY: the pointers point into `_strings`, which lives as long as the value and is never changed
unsafe impl Send for Tabs {}
// SAFETY: as above: read only
unsafe impl Sync for Tabs {}

fn rows_by_id() -> &'static HashMap<String, CatalogueRow> {
    static ROWS: OnceLock<HashMap<String, CatalogueRow>> = OnceLock::new();
    ROWS.get_or_init(|| catalogue().into_iter().map(|r| (r.id.clone(), r)).collect())
}

fn tabs() -> &'static Tabs {
    static TABS_MADE: OnceLock<Tabs> = OnceLock::new();
    TABS_MADE.get_or_init(|| {
        let arrangement: HashMap<String, Vec<String>> =
            serde_json::from_str(include_str!("../../../resources/symbols/toolbar-tabs.json"))
                .expect("the toolbar's tabs are JSON");
        let rows = rows_by_id();
        let mut strings = Vec::new();
        let mut keep = |text: &str| {
            let s = c_string(text);
            let p = s.as_ptr();
            strings.push(s);
            p
        };
        let tabs = TABS
            .iter()
            .map(|tab| {
                arrangement[*tab]
                    .iter()
                    .filter_map(|id| rows.get(id))
                    .map(|row| {
                        let preview = PREVIEWS
                            .iter()
                            .find(|(i, _)| *i == row.id)
                            .map_or(row.preview.as_str(), |(_, p)| p);
                        TtTemplate {
                            id: keep(&row.id),
                            preview: keep(preview),
                            command: keep(&row.command),
                            name: keep(&row.name),
                            name_en: keep(&row.name_en),
                            wide: WIDE.contains(&row.id.as_str()),
                        }
                    })
                    .collect()
            })
            .collect();
        Tabs {
            tabs,
            _strings: strings,
        }
    })
}

/// The templates of a tab (0 to 11, in the order the window names the tabs); `*count` gets their number.
///
/// # Safety
/// `count` points to a writable size.
#[no_mangle]
pub unsafe extern "C" fn tt_toolbar_templates(tab: usize, count: *mut usize) -> *const TtTemplate {
    let list = &tabs().tabs[tab];
    // SAFETY: a writable count (above)
    unsafe { *count = list.len() };
    list.as_ptr()
}

/// A template (its catalogue id, UTF-8) inserted at the selection, as a toolbar button inserts it: false when nothing
/// changed.
///
/// # Safety
/// `rows` is live; `id` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_insert_template(rows: *mut TtRows, id: *const c_char) -> bool {
    // SAFETY: NUL-terminated (above)
    let id = unsafe { CStr::from_ptr(id) }.to_string_lossy();
    let Some(row) = rows_by_id().get(id.as_ref()) else {
        return false;
    };
    // SAFETY: live (above)
    unsafe { super::rows::insert_row(rows, row) }
}

/// The matrix borders the picker offers, in its order.
const MATRIX_BORDERS: [&str; 6] = [
    "matrix", "pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix",
];

/// The picture of a matrix border's button (UTF-8, as long as the process): 0 plain, 1 parentheses, 2 brackets,
/// 3 braces, 4 bars, 5 double bars.
#[no_mangle]
pub extern "C" fn tt_matrix_border_preview(border: usize) -> *const c_char {
    static PREVIEWS_MADE: OnceLock<Vec<CString>> = OnceLock::new();
    PREVIEWS_MADE.get_or_init(|| {
        MATRIX_BORDERS
            .iter()
            .map(|b| c_string(&format!("\\begin{{{b}}}a\\end{{{b}}}")))
            .collect()
    })[border]
        .as_ptr()
}

/// A rows × columns matrix with a border (as `tt_matrix_border_preview` numbers them), each cell an empty slot,
/// inserted at the selection (createMatrixCommand): false when nothing changed.
///
/// # Safety
/// `rows` is live.
#[no_mangle]
pub unsafe extern "C" fn tt_rows_insert_matrix(
    rows: *mut TtRows,
    matrix_rows: usize,
    columns: usize,
    border: usize,
) -> bool {
    let b = MATRIX_BORDERS[border];
    let body = vec![vec!["\\placeholder{}"; columns].join(" & "); matrix_rows].join(" \\\\ ");
    let row = CatalogueRow {
        exact: true,
        id: format!("custom-{b}-{matrix_rows}x{columns}"),
        command: format!("\\begin{{{b}}}"),
        tab: Tab::Matrix,
        template: format!("\\begin{{{b}}}{body}\\end{{{b}}}"),
        preview: format!("\\begin{{{b}}}a\\end{{{b}}}"),
        name: String::new(),
        name_en: String::new(),
        words: Vec::new(),
        priority: 120,
    };
    // SAFETY: live (above)
    unsafe { super::rows::insert_row(rows, &row) }
}

#[cfg(test)]
mod tests {
    use super::{rows_by_id, tabs, TABS};
    use std::collections::HashMap;

    fn arrangement() -> HashMap<String, Vec<String>> {
        serde_json::from_str(include_str!("../../../resources/symbols/toolbar-tabs.json")).unwrap()
    }

    #[test]
    fn every_arranged_id_is_a_catalogue_row() {
        let arrangement = arrangement();
        let rows = rows_by_id();
        for (tab, ids) in &arrangement {
            assert!(
                TABS.contains(&tab.as_str()),
                "a tab the window does not name: {tab}"
            );
            for id in ids {
                assert!(rows.contains_key(id), "{tab}: no catalogue row {id}");
            }
        }
        for tab in TABS {
            assert!(
                arrangement.contains_key(tab),
                "no arrangement for the tab {tab}"
            );
        }
    }

    #[test]
    fn only_physics_has_wide_cards() {
        for (tab, templates) in TABS.iter().zip(&tabs().tabs) {
            assert_eq!(templates.iter().any(|t| t.wide), *tab == "physics", "{tab}");
        }
    }
}
