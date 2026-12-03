//! The LaTeX adapter's tables and shared helpers: font families and roles, arrow fills, the conversion context,
//! alignment pieces. Ported from ui/kernel/src/layout/adapter-tables.ts.

use crate::arith::{decimal_to_scaled, nx_plus_y, xn_over_d};
use crate::parse::{AtomId, AtomType, ParseMode, Tree};

/// Families as LaTeX allocates them with the Computer Modern preamble; a profile's own come from its data.
pub mod fam {
    pub const RM: i64 = 0;
    pub const BF: i64 = 7;
    /// outline-drawn operators (rare integrals from STIX Two Math); not a TeX family
    pub const PATHS: i64 = 20;
    /// the editor's letter font (system fonts, measured): italic, upright, bold, bold italic
    pub const LETTER_IT: i64 = 21;
    pub const LETTER_UP: i64 = 22;
    pub const LETTER_BF: i64 = 23;
    pub const LETTER_BF_IT: i64 = 24;
    /// stmaryrd's symbol font (stmary10, 7, 5), when the profile's data has it
    pub const STMRY: i64 = 33;
    /// upgreek's upright Greek (eurm10, 7, 5), when the data has it
    pub const EUR: i64 = 34;
    /// bbm.sty's \mathbbm: a double-struck alphabet drawn from outlines
    pub const BBM: i64 = 35;
    /// exam-zh's congruence and similarity signs and their negations, drawn from outlines
    pub const EXAMZH: i64 = 36;
}

/// Fonts of packages the reference preamble loads, set up as families when the profile's data has them.
pub const PACKAGE_FAMILIES: [(i64, [&str; 3]); 2] = [
    (fam::STMRY, ["stmary10", "stmary7", "stmary5"]),
    (fam::EUR, ["eurm10", "eurm7", "eurm5"]),
];

/// The family of each math alphabet and symbol font (ProfileData.roles); absent roles are `NONE`.
#[derive(Clone, Copy)]
pub struct Roles {
    pub rm: i64,
    pub mi: i64,
    pub sy: i64,
    pub ex: i64,
    pub bf: i64,
    pub bm: i64,
    pub bmsy: i64,
    pub bmex: i64,
    pub sf: i64,
    pub tt: i64,
    pub it: i64,
    pub cal: i64,
    pub bb: i64,
    pub scr: i64,
    pub frak: i64,
}

/// A role a profile does not have (no family number equals it).
pub const NONE: i64 = i64::MIN;

impl Roles {
    pub fn from_map(m: &std::collections::HashMap<String, i64>) -> Roles {
        let g = |k: &str| m.get(k).copied().unwrap_or(NONE);
        Roles {
            rm: g("rm"),
            mi: g("mi"),
            sy: g("sy"),
            ex: g("ex"),
            bf: g("bf"),
            bm: g("bm"),
            bmsy: g("bmsy"),
            bmex: g("bmex"),
            sf: g("sf"),
            tt: g("tt"),
            it: g("it"),
            cal: g("cal"),
            bb: g("bb"),
            scr: g("scr"),
            frak: g("frak"),
        }
    }

    /// The family a math alphabet command sets (\mathgroup), NONE when the profile has no such role.
    pub fn alphabet(&self, cmd: &str) -> Option<i64> {
        Some(match cmd {
            "\\mathrm" => self.rm,
            "\\mathnormal" => self.mi,
            "\\mathcal" => self.cal,
            "\\mathbb" => self.bb,
            "\\mathscr" => self.scr,
            "\\mathbf" => self.bf,
            "\\mathsf" => self.sf,
            "\\mathtt" => self.tt,
            "\\mathit" => self.it,
            "\\mathfrak" => self.frak,
            _ => return None,
        })
    }
}

/// Greek in the Computer Modern fonts: capitals at codes 0-10, lower case at 11-39 of the math italic fonts.
pub const UPPER_GREEK: &str = "ΓΔΘΛΞΠΣΥΦΨΩ";
pub const LOWER_GREEK: &str = "αβγδϵζηθικλμνξπρστυϕχψωεϑϖϱςφ";

pub const PT: i64 = 65536;

/// bm.sty's poor man's bold step: \mkern.4mu (mu glue widths are in sp of mu).
pub const PMB_STEP: i64 = 26214; // Math.round(0.4 * 65536)

/// Context while converting a list.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    /// \fam inside a math alphabet, -1 outside
    pub fam: i64,
    /// inside \bm{...}: map families to their bold versions
    pub bold: bool,
    /// inside \operatorname: \newmcodes@ math codes
    pub operator: bool,
    /// inside real display math (LaTeX's \if@display)
    pub display: bool,
    /// inside bm's \boldmath box: characters with no bold family stay as they are
    pub boldmath: bool,
    /// inside bbm.sty's \mathbbm: its \mathbb is the outline alphabet
    pub bbm: bool,
}

pub const BASE_CTX: Ctx = Ctx {
    fam: -1,
    bold: false,
    operator: false,
    display: false,
    boldmath: false,
    bbm: false,
};

/// The closing delimiter of each opening one (the kernel's RIGHT_DELIM).
pub const RIGHT_FENCE: &[(&str, &str)] = &[
    ("(", ")"),
    ("{", "}"),
    ("[", "]"),
    ("|", "|"),
    ("\\lbrace", "\\rbrace"),
    ("\\lparen", "\\rparen"),
    ("\\{", "\\}"),
    ("\\langle", "\\rangle"),
    ("\\lfloor", "\\rfloor"),
    ("\\lceil", "\\rceil"),
    ("\\vert", "\\vert"),
    ("\\lvert", "\\rvert"),
    ("\\Vert", "\\Vert"),
    ("\\lVert", "\\rVert"),
    ("\\lbrack", "\\rbrack"),
    ("\\ulcorner", "\\urcorner"),
    ("\\llcorner", "\\lrcorner"),
    ("\\lgroup", "\\rgroup"),
    ("\\lmoustache", "\\rmoustache"),
];

pub fn right_fence(l: &str) -> Option<&'static str> {
    RIGHT_FENCE.iter().find(|(a, _)| *a == l).map(|(_, b)| *b)
}

/// The opening delimiter of a closing one (the later of two equal closing ones wins, as Object.fromEntries does).
pub fn left_fence(r: &str) -> Option<&'static str> {
    RIGHT_FENCE
        .iter()
        .rev()
        .find(|(_, b)| *b == r)
        .map(|(a, _)| *a)
}

/// A piece of an amsmath arrow fill: a command, or a braced group of commands.
#[derive(Clone, Copy)]
pub enum FillPiece {
    One(&'static str),
    Group(&'static [&'static str]),
}

/// amsmath arrow fills: [left piece, repeated piece, right piece].
pub type ArrowFill = [FillPiece; 3];

use FillPiece::{Group, One};

const fn fill(a: &'static str, b: &'static str, c: &'static str) -> ArrowFill {
    [One(a), One(b), One(c)]
}

pub const FILL_RIGHT: ArrowFill = fill("\\relbar", "\\relbar", "\\rightarrow");
pub const FILL_LEFT: ArrowFill = fill("\\leftarrow", "\\relbar", "\\relbar");
pub const FILL_LEFTRIGHT: ArrowFill = fill("\\leftarrow", "\\relbar", "\\rightarrow");
const FILL_RIGHT2: ArrowFill = fill("\\Relbar", "\\Relbar", "\\Rightarrow");
const FILL_LEFT2: ArrowFill = fill("\\Leftarrow", "\\Relbar", "\\Relbar");
const FILL_LEFTRIGHT2: ArrowFill = fill("\\Leftarrow", "\\Relbar", "\\Rightarrow");
const FILL_RHU: ArrowFill = fill("\\relbar", "\\relbar", "\\rightharpoonup");
const FILL_RHD: ArrowFill = fill("\\relbar", "\\relbar", "\\rightharpoondown");
const FILL_LHU: ArrowFill = fill("\\leftharpoonup", "\\relbar", "\\relbar");
const FILL_LHD: ArrowFill = fill("\\leftharpoondown", "\\relbar", "\\relbar");
const FILL_LONGRIGHT: ArrowFill = fill("\\relbar", "\\relbar", "\\longrightarrow");
const FILL_LONGLEFT: ArrowFill = fill("\\longleftarrow", "\\relbar", "\\relbar");
const FILL_HOOKLEFT: ArrowFill = [
    One("\\leftarrow"),
    One("\\relbar"),
    Group(&["\\relbar", "\\joinrel", "\\rhook"]),
];
const FILL_HOOKRIGHT: ArrowFill = [
    Group(&["\\lhook", "\\joinrel", "\\relbar"]),
    One("\\relbar"),
    One("\\rightarrow"),
];
const FILL_MAPSTO: ArrowFill = [
    Group(&["\\mapstochar", "\\relbar"]),
    One("\\relbar"),
    One("\\rightarrow"),
];
const FILL_EQUAL: ArrowFill = fill("\\Relbar", "\\Relbar", "\\Relbar");
const FILL_LONGLEFTRIGHT2: ArrowFill = fill("\\Longleftarrow", "\\Relbar", "\\Longrightarrow");
const FILL_LONGLEFTRIGHT: ArrowFill = fill("\\longleftarrow", "\\relbar", "\\longrightarrow");
const FILL_LONGLEFT2: ArrowFill = fill("\\Longleftarrow", "\\Relbar", "\\Relbar");
const FILL_LONGRIGHT2: ArrowFill = fill("\\Relbar", "\\Relbar", "\\Longrightarrow");
const FILL_TWOHEADRIGHT: ArrowFill = fill("\\relbar", "\\relbar", "\\twoheadrightarrow");
const FILL_TWOHEADLEFT: ArrowFill = fill("\\twoheadleftarrow", "\\relbar", "\\relbar");

/// amsmath \overrightarrow etc.: the fill and whether it is under the content.
pub fn over_arrow(cmd: &str) -> Option<(ArrowFill, bool)> {
    Some(match cmd {
        "\\overrightarrow" => (FILL_RIGHT, false),
        "\\overleftarrow" => (FILL_LEFT, false),
        "\\overleftrightarrow" => (FILL_LEFTRIGHT, false),
        "\\underrightarrow" => (FILL_RIGHT, true),
        "\\underleftarrow" => (FILL_LEFT, true),
        "\\underleftrightarrow" => (FILL_LEFTRIGHT, true),
        _ => return None,
    })
}

/// Where mathtools passes the labels a control space: before, after or on both sides of them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LabelSpace {
    None,
    Pre,
    Post,
    Both,
}

/// \ext@arrow #1#2#3#4 (script kerns, measuring kerns) and the fill.
#[derive(Clone, Copy)]
pub struct ExtArrow {
    pub k: [i64; 4],
    pub fill: ArrowFill,
    pub space: LabelSpace,
}

const fn ext(k: [i64; 4], fill: ArrowFill) -> ExtArrow {
    ExtArrow {
        k,
        fill,
        space: LabelSpace::None,
    }
}

pub fn ext_arrow(cmd: &str) -> Option<ExtArrow> {
    Some(match cmd {
        "\\xrightarrow" => ext([0, 3, 5, 9], FILL_RIGHT),
        "\\xleftarrow" => ext([3, 0, 9, 5], FILL_LEFT),
        "\\xleftrightarrow" => ext([3, 0, 9, 5], FILL_LEFTRIGHT),
        "\\xRightarrow" => ExtArrow {
            space: LabelSpace::Post,
            ..ext([0, 0, 5, 5], FILL_RIGHT2)
        },
        "\\xLeftarrow" => ExtArrow {
            space: LabelSpace::Pre,
            ..ext([0, 0, 5, 5], FILL_LEFT2)
        },
        "\\xLeftrightarrow" => ExtArrow {
            space: LabelSpace::Both,
            ..ext([0, 0, 5, 5], FILL_LEFTRIGHT2)
        },
        "\\xrightharpoondown" => ext([0, 3, 5, 9], FILL_RHD),
        "\\xrightharpoonup" => ext([0, 3, 5, 9], FILL_RHU),
        "\\xleftharpoondown" => ext([3, 0, 9, 5], FILL_LHD),
        "\\xleftharpoonup" => ext([3, 0, 9, 5], FILL_LHU),
        "\\xlongrightarrow" => ext([0, 3, 5, 9], FILL_LONGRIGHT),
        "\\xlongleftarrow" => ext([3, 0, 9, 5], FILL_LONGLEFT),
        "\\xhookleftarrow" => ext([3, 0, 9, 5], FILL_HOOKLEFT),
        "\\xhookrightarrow" => ext([3, 0, 9, 5], FILL_HOOKRIGHT),
        "\\xmapsto" => ext([0, 3, 9, 5], FILL_MAPSTO),
        "\\xlongequal" => ext([0, 0, 9, 9], FILL_EQUAL),
        "\\xLongleftrightarrow" => ext([0, 0, 9, 9], FILL_LONGLEFTRIGHT2),
        "\\xlongleftrightarrow" => ext([0, 0, 9, 9], FILL_LONGLEFTRIGHT),
        "\\xLongleftarrow" => ext([0, 0, 9, 9], FILL_LONGLEFT2),
        "\\xLongrightarrow" => ext([0, 0, 9, 9], FILL_LONGRIGHT2),
        "\\xtwoheadrightarrow" => ext([0, 5, 40, 0], FILL_TWOHEADRIGHT),
        "\\xtwoheadleftarrow" => ext([5, 0, 0, 40], FILL_TWOHEADLEFT),
        _ => return None,
    })
}

/// mathtools' harpoon pairs: the upper and the lower \ext@arrow.
pub fn ext_harpoons(cmd: &str) -> Option<[ExtArrow; 2]> {
    let pair = |a: &str, b: &str| Some([ext_arrow(a)?, ext_arrow(b)?]);
    match cmd {
        "\\xrightleftharpoons" => pair("\\xrightharpoonup", "\\xleftharpoondown"),
        "\\xleftrightharpoons" => pair("\\xleftharpoonup", "\\xrightharpoondown"),
        _ => None,
    }
}

/// amsmath's dots commands: what each one is before it looks at the next token.
pub fn smart_dots(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "\\dots" => "dots",
        "\\dotsc" => "dotsc",
        "\\dotso" => "dotso",
        "\\cdots" | "\\dotsb" | "\\dotsm" => "cdots",
        "\\dotsi" => "dotsi",
        _ => return None,
    })
}

/// amsmath \rightdelim@
pub const RIGHT_DELIM_TOKENS: &[&str] = &[
    ")",
    "]",
    "\\rbrack",
    "\\}",
    "\\rbrace",
    "\\rangle",
    "\\rceil",
    "\\rfloor",
    "\\rgroup",
    "\\rmoustache",
    "\\right",
    "\\bigr",
    "\\biggr",
    "\\Bigr",
    "\\Biggr",
];

/// amsmath's \tag / \tag* atom.
pub fn is_tag_atom(tree: &Tree, a: AtomId) -> bool {
    let c = &tree.atom(a).command;
    c == "\\tag" || c == "\\tag*"
}

/// amsmath's \intertext, mathtools' \shortintertext.
pub fn is_intertext_atom(tree: &Tree, a: AtomId) -> bool {
    let c = &tree.atom(a).command;
    c == "\\intertext" || c == "\\shortintertext"
}

fn value_of(tree: &Tree, a: AtomId) -> &str {
    tree.atom(a).value.as_deref().unwrap_or("")
}

/// Text without its leading spaces (TeX skips them at the start of a cell) and, with `end`, its trailing ones.
pub fn trim_text(tree: &Tree, atoms: &[AtomId], end: bool) -> Vec<AtomId> {
    let space = |x: AtomId| {
        tree.is(x, AtomType::First)
            || (tree.atom(x).mode == ParseMode::Text && value_of(tree, x).trim().is_empty())
    };
    let (mut i, mut j) = (0, atoms.len());
    while i < j && space(atoms[i]) {
        i += 1;
    }
    while end && j > i && space(atoms[j - 1]) {
        j -= 1;
    }
    let mut out: Vec<AtomId> = atoms[..i]
        .iter()
        .copied()
        .filter(|&x| tree.is(x, AtomType::First))
        .collect();
    out.extend_from_slice(&atoms[i..j]);
    out
}

/// A tabular cell without its leading and trailing spaces (the template's \ignorespaces, \unskip).
pub fn trim_spaces(tree: &Tree, cell: &[AtomId]) -> Vec<AtomId> {
    let is_space = |x: AtomId| tree.is(x, AtomType::Text) && value_of(tree, x).trim().is_empty();
    let (mut i, mut j) = (0, cell.len());
    while i < j && (tree.is(cell[i], AtomType::First) || is_space(cell[i])) {
        i += 1;
    }
    while j > i && is_space(cell[j - 1]) {
        j -= 1;
    }
    let mut out: Vec<AtomId> = cell[..i]
        .iter()
        .copied()
        .filter(|&x| tree.is(x, AtomType::First))
        .collect();
    out.extend_from_slice(&cell[i..j]);
    out
}

/// TeX's scaling of a dimen by a decimal factor such as .6\dimen@ (tex.web 455).
pub fn tex_scale(factor: &str, v: i64) -> i64 {
    let (ip, fp) = factor.split_once('.').unwrap_or((factor, ""));
    let int_part = if ip.is_empty() {
        0
    } else {
        ip.parse::<i64>().unwrap_or(0)
    };
    let f = decimal_to_scaled(&format!("0.{fp}"));
    let (negative, v) = if v < 0 { (true, -v) } else { (false, v) };
    let r = nx_plus_y(int_part, v, xn_over_d(v, f, 0o200000));
    if negative {
        -r
    } else {
        r
    }
}

/// A column specification's tokens with their arguments; *{n}{spec} expanded (array.sty's \NC@rewrite@*).
pub fn spec_tokens(spec: &str) -> Vec<(char, Option<String>)> {
    let mut spec: Vec<char> = spec.chars().collect();
    let mut out = Vec::new();
    let group = |spec: &[char], mut i: usize| -> (String, usize) {
        while spec.get(i) == Some(&' ') {
            i += 1;
        }
        if spec.get(i) != Some(&'{') {
            return (spec.get(i).map(|c| c.to_string()).unwrap_or_default(), i);
        }
        let mut depth = 0;
        for k in i..spec.len() {
            if spec[k] == '{' {
                depth += 1;
            } else if spec[k] == '}' {
                depth -= 1;
                if depth == 0 {
                    return (spec[i + 1..k].iter().collect(), k);
                }
            }
        }
        (spec[i + 1..].iter().collect(), spec.len())
    };
    let mut i = 0;
    while i < spec.len() {
        let ch = spec[i];
        if ch == ' ' {
            i += 1;
            continue;
        }
        if ch == '*' {
            let (n, i1) = group(&spec, i + 1);
            let (cols, i2) = group(&spec, i1 + 1);
            let count = crate::parse::js::parse_int(&n, 10);
            let count = if count.is_nan() || count < 0.0 {
                0
            } else {
                count as usize
            };
            let mut next: Vec<char> = spec[..i].to_vec();
            for _ in 0..count {
                next.extend(cols.chars());
            }
            if i2 < spec.len() {
                next.extend_from_slice(&spec[i2 + 1..]);
            }
            spec = next;
            continue;
        }
        if "pmb@!<>;".contains(ch) {
            let (arg, end) = group(&spec, i + 1);
            out.push((ch, Some(arg)));
            i = end + 1;
            continue;
        }
        out.push((ch, None));
        i += 1;
    }
    out
}

/// array.sty's template pieces between the cells (\@mkpream).
#[derive(Clone, Debug)]
pub enum ArrayPiece {
    /// \hskip\col@sep
    Acol,
    /// | (pattern "solid"), arydshln's : ("") and ;{dash/gap}
    Rule(String),
    /// \hskip\doublerulesep between two rules
    Dbl,
    /// @{...}, !{...}: the index-th of the specification's
    Content(String, usize),
}

/// One column's template: pieces, the cell's alignment (p, m, b: a paragraph `width` wide), >{...} and <{...}.
#[derive(Clone, Debug)]
pub struct ArrayColumn {
    pub pre: Vec<ArrayPiece>,
    pub align: char,
    pub width: Option<String>,
    pub before: Vec<String>,
    pub after: Vec<String>,
    pub post: Vec<ArrayPiece>,
}

/// The array parameters a formula may set before an array.
#[derive(Clone, Debug, Default)]
pub struct ArrayParams {
    pub stretch: Option<String>,
    pub colsep: Option<i64>,
    pub tabcolsep: Option<i64>,
    pub rulewidth: Option<i64>,
    pub doublerulesep: Option<i64>,
    pub extrarowheight: Option<i64>,
}
