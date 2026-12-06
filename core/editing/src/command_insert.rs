//! A toolbar, candidate or shortcut command going into the formula (ui/editor/src/editor/commandInsertion.ts, the
//! kernel's kernelInsertToolbarTemplate): with a selection the template wraps it; with a collapsed caret, accents,
//! scripts and styles take the expression before the caret. One step of the history. Ctrl+G and a letter types a Greek
//! letter (greekLetterHotkeys.ts).

use crate::editor::{After, Editor, Insertion, Styled};
use crate::history::EditKind;
use crate::model::Mode;
use typeset::commands::CatalogueRow;
use typeset::parse::types::{SVal, Style};

// The rows whose template takes the expression before a collapsed caret, by id, and the commands that do.
const PREVIOUS_TARGET_IDS: &[&str] = &[
    "scripts",
    "lower-script",
    "upper-script",
    "power",
    "subscript",
    "degree",
    "overline",
    "underline",
    "hat",
    "widehat",
    "tilde",
    "widetilde",
    "dotaccent",
    "ddotaccent",
    "checkaccent",
    "breveaccent",
    "acuteaccent",
    "graveaccent",
    "ringaccent",
    "overrightarrow",
    "overleftarrow",
    "overleftrightarrow",
    "overleftharpoon",
    "overrightharpoon",
    "overarc",
    "overgroup",
    "overparen",
    "overlinesegment",
    "underarc",
    "undergroup",
    "underparen",
    "underleftarrow",
    "underrightarrow",
    "underleftrightarrow",
    "underlinesegment",
    "overbrace",
    "underbrace",
    "overset",
    "underset",
    "overunderset",
    "stackrel",
    "stackbin",
    "vector",
    "unitvector",
    "timederivative",
    "timesecond",
    "boxed",
    "evalbar",
    "boldsymbol",
    "blackboard-bold",
    "math-italic",
    "math-roman",
    "math-sans",
    "math-typewriter",
    "math-calligraphic",
    "math-script",
    "math-fraktur",
    "bold-symbol",
    "math-normal",
];

const PREVIOUS_TARGET_COMMANDS: &[&str] = &[
    "acute",
    "grave",
    "dot",
    "ddot",
    "dddot",
    "ddddot",
    "tilde",
    "widetilde",
    "bar",
    "breve",
    "check",
    "hat",
    "widehat",
    "vec",
    "overline",
    "underline",
    "overrightarrow",
    "overleftarrow",
    "overleftrightarrow",
    "overleftharpoon",
    "overrightharpoon",
    "overarc",
    "overgroup",
    "overparen",
    "overlinesegment",
    "underarc",
    "undergroup",
    "underparen",
    "underleftarrow",
    "underrightarrow",
    "underleftrightarrow",
    "underlinesegment",
    "mathring",
    "boxed",
    "mathbf",
    "boldsymbol",
    "mathbb",
    "mathit",
    "mathrm",
    "mathsf",
    "mathtt",
    "mathcal",
    "mathscr",
    "mathfrak",
    "mathnormal",
];

// Before the caret, these are no expression to take: operators, relations and arrows (today's pattern, spelled out).
const NOT_TARGETS: &[&str] = &[
    "pm",
    "mp",
    "times",
    "div",
    "cdot",
    "ast",
    "star",
    "circ",
    "bullet",
    "cap",
    "cup",
    "land",
    "lor",
    "le",
    "leq",
    "ge",
    "geq",
    "ne",
    "neq",
    "approx",
    "equiv",
    "sim",
    "simeq",
    "cong",
    "propto",
    "in",
    "notin",
    "subsete",
    "subseteq",
    "supsete",
    "supseteq",
    "parallel",
    "perp",
    "mid",
    "nmid",
    "to",
    "leftarrow",
    "rightarrow",
    "leftrightarrow",
    "Rightarrow",
    "Leftarrow",
    "Leftrightarrow",
];

fn targets_previous(row: &CatalogueRow) -> bool {
    PREVIOUS_TARGET_IDS.contains(&row.id.as_str())
        || row
            .command
            .trim()
            .strip_prefix('\\')
            .is_some_and(|n| PREVIOUS_TARGET_COMMANDS.contains(&n))
}

fn not_a_target(latex: &str) -> bool {
    if !latex.is_empty() && latex.chars().all(|c| "+-*/=<>:,;.!?".contains(c)) {
        return true;
    }
    latex
        .strip_prefix('\\')
        .is_some_and(|n| NOT_TARGETS.contains(&n))
}

/// The template with the `index`-th placeholder replaced.
fn replace_placeholder(template: &str, index: usize, replacement: &str) -> Option<String> {
    let parts: Vec<&str> = template.split("\\placeholder{}").collect();
    if index + 1 >= parts.len() {
        return None;
    }
    let mut out = String::new();
    for (i, part) in parts.iter().enumerate() {
        out.push_str(part);
        if i + 1 < parts.len() {
            out.push_str(if i == index {
                replacement
            } else {
                "\\placeholder{}"
            });
        }
    }
    Some(out)
}

/// What a command inserts around a selection's LaTeX (templateForSelection).
fn template_for(row: &CatalogueRow, selected: &str) -> String {
    if selected.is_empty() {
        return row.template.clone();
    }
    let s = selected;
    let template = &row.template;
    match row.id.as_str() {
        "scripts" => format!("{s}_{{\\placeholder{{}}}}^{{\\placeholder{{}}}}"),
        "lower-script" | "subscript" => format!("{s}_{{\\placeholder{{}}}}"),
        "upper-script" | "power" => format!("{s}^{{\\placeholder{{}}}}"),
        "degree" => format!("{s}^{{\\circ}}"),
        "overset" | "underset" | "stackrel" | "stackbin" => {
            replace_placeholder(template, 1, s).unwrap_or_else(|| template.clone())
        }
        "overunderset" => replace_placeholder(template, 2, s).unwrap_or_else(|| template.clone()),
        "sum" | "series" => format!("\\sum_{{\\placeholder{{}}}}^{{\\placeholder{{}}}} {s}"),
        "prod" | "productseries" => format!("\\prod_{{\\placeholder{{}}}}^{{\\placeholder{{}}}} {s}"),
        "int" => format!("\\int_{{\\placeholder{{}}}}^{{\\placeholder{{}}}} {s}\\,\\mathrm{{d}}\\placeholder{{}}"),
        "intplain" => format!("\\int {s}\\,\\mathrm{{d}}\\placeholder{{}}"),
        "lineintegral" => format!("\\int_{{C}} {s}\\,\\mathrm{{d}}s"),
        "surfaceintegral" => format!("\\iint_{{S}} {s}\\,\\mathrm{{d}}S"),
        "volumeintegral" => format!("\\iiint_{{V}} {s}\\,\\mathrm{{d}}V"),
        "closed-surface-integral" => format!("\\oiint_{{S}} {s}\\,\\mathrm{{d}}S"),
        "closed-volume-integral" => format!("\\oiiint_{{V}} {s}\\,\\mathrm{{d}}V"),
        "frac" | "smallfrac" | "displayfrac" => format!("{}{{{s}}}{{\\placeholder{{}}}}", row.command),
        "sqrt" => format!("\\sqrt{{{s}}}"),
        "parentheses" => format!("\\left({s}\\right)"),
        "brackets" => format!("\\left[{s}\\right]"),
        "braces" => format!("\\left\\{{{s}\\right\\}}"),
        "absolute" => format!("\\left|{s}\\right|"),
        _ => template.replacen("\\placeholder{}", s, 1),
    }
}

// Ctrl+G and a letter: the Greek letter on that key (Shift: the capital; capitals Greek shares with Latin are Latin).
const GREEK_KEYS: [(char, &str, &str); 24] = [
    ('a', "\\alpha", "A"),
    ('b', "\\beta", "B"),
    ('g', "\\gamma", "\\Gamma"),
    ('d', "\\delta", "\\Delta"),
    ('e', "\\epsilon", "E"),
    ('z', "\\zeta", "Z"),
    ('h', "\\eta", "H"),
    ('q', "\\theta", "\\Theta"),
    ('i', "\\iota", "I"),
    ('k', "\\kappa", "K"),
    ('l', "\\lambda", "\\Lambda"),
    ('m', "\\mu", "M"),
    ('n', "\\nu", "N"),
    ('x', "\\xi", "\\Xi"),
    // LaTeX has no \omicron: the Latin o
    ('o', "o", "O"),
    ('p', "\\pi", "\\Pi"),
    ('r', "\\rho", "P"),
    ('s', "\\sigma", "\\Sigma"),
    ('t', "\\tau", "T"),
    ('u', "\\upsilon", "\\Upsilon"),
    ('f', "\\phi", "\\Phi"),
    ('c', "\\chi", "X"),
    ('y', "\\psi", "\\Psi"),
    ('w', "\\omega", "\\Omega"),
];

/// The Greek letter Ctrl+G and a key type (`shift`: the capital).
pub fn greek_for_key(key: char, shift: bool) -> Option<&'static str> {
    let key = key.to_ascii_lowercase();
    GREEK_KEYS
        .iter()
        .find(|(k, ..)| *k == key)
        .map(|&(_, lower, upper)| if shift { upper } else { lower })
}

impl Editor {
    /// The expression before a collapsed caret a command takes (previousExpressionSelection): the selection one step
    /// back, unless it is nothing, a placeholder, an operator, a relation or an arrow.
    fn previous_expression(&mut self) -> Option<(usize, usize, String)> {
        let m = &self.model;
        if m.mode != Mode::Math
            || !m.selection_is_collapsed()
            || m.position() == 0
            || self.latex_group().is_some()
        {
            return None;
        }
        let (anchor, position) = (m.anchor(), m.position());
        crate::selection::extend(&mut self.model, crate::navigation::Direction::Back);
        let m = &self.model;
        let latex = if m.selection_is_collapsed() {
            String::new()
        } else {
            m.latex_of(m.range().0, m.range().1, true)
                .trim()
                .to_string()
        };
        let range = (m.anchor(), m.position());
        self.model.set_selection(anchor, position);
        if latex.is_empty() || latex == "\\placeholder{}" || not_a_target(&latex) {
            return None;
        }
        Some((range.0, range.1, latex))
    }

    /// Insert a catalogue row's template (a toolbar button, a candidate, a shortcut): false when nothing changed, the
    /// selection back where it was.
    pub fn insert_command(&mut self, row: &CatalogueRow) -> bool {
        let before = self.snapshot();
        let (anchor, position) = (self.model.anchor(), self.model.position());
        let previous = if self.model.selection_is_collapsed() && targets_previous(row) {
            self.previous_expression()
        } else {
            None
        };
        let selected = match &previous {
            Some((a, p, latex)) => {
                self.model.set_selection(*a, *p);
                latex.clone()
            }
            None if self.model.selection_is_collapsed() => String::new(),
            None => {
                let (lo, hi) = self.model.range();
                self.model.latex_of(lo, hi, true)
            }
        };
        let template = template_for(row, &selected);
        if !self.insert_template(&template) || self.model.latex() == before.latex {
            self.model.set_selection(anchor, position);
            return false;
        }
        self.record(before, EditKind::Replace);
        self.personal.record(&row.id, crate::editor::now_ms());
        true
    }

    /// A toolbar template at the selection (kernelInsertToolbarTemplate): its first empty slot is selected, else the
    /// caret goes after it; typed straight into a script or accent, it leaves it as direct input does.
    fn insert_template(&mut self, template: &str) -> bool {
        let m = &self.model;
        let before = m.at(m.range().1);
        let (parent, branch) = before.map_or((None, None), |b| {
            (m.tree.atom(b).parent, m.tree.atom(b).parent_branch)
        });
        let after = if template.contains("\\placeholder{}") {
            After::Placeholder
        } else {
            After::After
        };
        let mut style = Style::new();
        style.set_str("variant", "normal");
        style.set("variantStyle", SVal::Undefined);
        if !self.insert(
            template,
            Insertion::ReplaceSelection,
            after,
            Styled::Typed(style),
        ) {
            return false;
        }
        if after == After::After {
            let m = &self.model;
            let atom = m.at(m.position());
            if atom.is_some_and(|a| {
                m.tree.atom(a).parent == parent && m.tree.atom(a).parent_branch == branch
            }) && !self.auto_exit_accent(atom)
            {
                self.auto_exit_script(atom);
            }
        }
        self.relayout();
        true
    }

    /// The letter after Ctrl+G: its Greek letter goes in as a command (false: no Greek letter on that key).
    pub(crate) fn greek_key(&mut self, c: char, shift: bool) -> bool {
        let Some(latex) = greek_for_key(c, shift) else {
            return false;
        };
        let row = CatalogueRow {
            exact: true,
            id: format!("greek-hotkey-{}", latex.trim_start_matches('\\')),
            command: latex.to_string(),
            tab: typeset::commands::Tab::Greek,
            template: latex.to_string(),
            preview: latex.to_string(),
            name: String::new(),
            name_en: String::new(),
            words: Vec::new(),
            priority: 0,
        };
        self.insert_command(&row);
        true
    }
}
