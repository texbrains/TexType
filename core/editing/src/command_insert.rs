//! A toolbar, candidate or shortcut command going into the formula (ui/editor/src/editor/commandInsertion.ts, the
//! kernel's kernelInsertToolbarTemplate): with a selection the template wraps it; with a collapsed caret, accents,
//! scripts and styles take the expression before the caret. One step of the history. Ctrl+G and a letter types a Greek
//! letter (greekLetterHotkeys.ts).

use crate::editor::{After, Editor, Insertion, Styled};
use crate::history::EditKind;
use crate::model::Mode;
use typeset::commands::{CatalogueRow, Structure, What};
use typeset::parse::atom::{AtomId, Tree};
use typeset::parse::types::{AtomType, Branch, BranchName, SVal, Style};
use typeset::render::parse_for_editor;

// Characters before the caret that are no expression to take (an operator, a relation, punctuation typed as itself).
const NOT_TARGET_CHARS: &str = "+-*/=<>:,;.!?";

/// The template with the `index`-th placeholder replaced; a space after a command name the replacement's letters
/// would otherwise lengthen (`\langle` before `q`).
fn replace_placeholder(template: &str, index: usize, replacement: &str) -> Option<String> {
    let parts: Vec<&str> = template.split("\\placeholder{}").collect();
    if index + 1 >= parts.len() {
        return None;
    }
    let mut out = String::new();
    for (i, part) in parts.iter().enumerate() {
        out.push_str(part);
        if i + 1 < parts.len() {
            if i == index {
                if ends_with_command_name(part)
                    && replacement.starts_with(|c: char| c.is_ascii_alphabetic())
                {
                    out.push(' ');
                }
                out.push_str(replacement);
            } else {
                out.push_str("\\placeholder{}");
            }
        }
    }
    Some(out)
}

// Whether `latex` ends with a control word (a backslash and letters).
fn ends_with_command_name(latex: &str) -> bool {
    let letters = latex.len()
        - latex
            .trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .len();
    letters > 0 && latex[..latex.len() - letters].ends_with('\\')
}

/// How a command's template wraps a selection, read from the template and the command table.
#[derive(Debug, PartialEq)]
pub(crate) struct Wrapping {
    /// the placeholder (by its order in the template) a selection fills: the first reached through bodies only (the
    /// summand, the integrand, the radicand, a base under its annotation), else the first; none when there is none
    /// (a template of scripts only takes the selection as their base)
    pub slot: Option<usize>,
    /// it decorates its main slot (an accent, a line, an arrow, an annotation, a box, a font style, scripts): it also
    /// takes the expression before a collapsed caret
    pub decorates: bool,
}

/// How `row`'s template wraps a selection.
pub(crate) fn wrapping(row: &CatalogueRow) -> Wrapping {
    // scripts alone attach to what is before them
    if row.template.starts_with(['^', '_']) {
        return Wrapping {
            slot: None,
            decorates: true,
        };
    }
    let tree =
        parse_for_editor(&row.template).expect("a catalogue template is LaTeX the editor reads");
    let placeholders: Vec<AtomId> = (0..tree.atoms.len() as u32)
        .map(AtomId)
        .filter(|&id| tree.is(id, AtomType::Placeholder))
        .collect();
    // a slot the editor's tree holds no atom for (a text accent's argument read in math): the template's first
    let written = row.template.matches("\\placeholder{}").count();
    if placeholders.len() != written {
        return Wrapping {
            slot: (written > 0).then_some(0),
            decorates: decoration(&row.command),
        };
    }
    let slot = placeholders
        .iter()
        .position(|&p| through_bodies(&tree, p))
        .or((!placeholders.is_empty()).then_some(0));
    let decorates = slot.is_some_and(|i| {
        carries_scripts(&tree, outermost(&tree, placeholders[i])) || decoration(&row.command)
    });
    Wrapping { slot, decorates }
}

// Whether `atom` is reached from the formula's top through bodies only.
fn through_bodies(tree: &Tree, mut atom: AtomId) -> bool {
    while let Some(parent) = tree.atom(atom).parent {
        if tree.atom(atom).parent_branch != Some(Branch::Named(BranchName::Body)) {
            return false;
        }
        atom = parent;
    }
    true
}

// Whether scripts sit on the atom at the formula's top: its own, or the scripts atom right after it (`x^{2}`,
// `\left.x\right|_{a}^{b}`).
fn carries_scripts(tree: &Tree, outer: AtomId) -> bool {
    let has = |id: AtomId| {
        let b = &tree.atom(id).branches;
        b.superscript.is_some() || b.subscript.is_some()
    };
    if has(outer) {
        return true;
    }
    let top = tree
        .atom(tree.root)
        .branches
        .body
        .as_deref()
        .unwrap_or_default();
    top.iter()
        .position(|&a| a == outer)
        .and_then(|i| top.get(i + 1))
        .is_some_and(|&next| tree.is(next, AtomType::Subsup) && has(next))
}

// The atom at the formula's top that holds `atom` (itself when it is at the top).
fn outermost(tree: &Tree, mut atom: AtomId) -> AtomId {
    while let Some(parent) = tree.atom(atom).parent {
        if tree.atom(parent).parent.is_none() {
            break;
        }
        atom = parent;
    }
    atom
}

// Whether the command decorates its argument, by its kind in the command table.
fn decoration(command: &str) -> bool {
    let Some(found) = command
        .trim()
        .strip_prefix('\\')
        .and_then(typeset::commands::command)
    else {
        return false;
    };
    matches!(
        found.what,
        What::Structure(
            Structure::Accent { .. }
                | Structure::WideAccent
                | Structure::Arc { .. }
                | Structure::UnderTilde
                | Structure::OverArrow { .. }
                | Structure::Line { .. }
                | Structure::Stack(_)
                | Structure::Boxed
                | Structure::Bracket { .. }
                | Structure::Style { .. }
                | Structure::UnicodeAlphabet(_)
                | Structure::Bold { .. }
        )
    )
}

/// What a command inserts around a selection's LaTeX (templateForSelection): the selection in the template's main slot
/// (`wrapping`); a template of scripts alone takes it as their base; a template with no slot replaces it.
fn template_for(row: &CatalogueRow, selected: &str) -> String {
    if selected.is_empty() {
        return row.template.clone();
    }
    if row.template.starts_with(['^', '_']) {
        return format!("{selected}{}", row.template);
    }
    match wrapping(row).slot {
        Some(slot) => replace_placeholder(&row.template, slot, selected)
            .expect("the slot is one of the template's"),
        None => row.template.clone(),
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
        if m.mode() != Mode::Math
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
        // one atom that is an operator, a relation (arrows are) or punctuation, by its class in the command table
        let (lo, hi) = m.range();
        let operator = hi == lo + 1
            && m.at(hi).is_some_and(|a| {
                [AtomType::Mbin, AtomType::Mrel, AtomType::Mpunct]
                    .iter()
                    .any(|&t| m.tree.is(a, t))
            });
        let range = (m.anchor(), m.position());
        self.model.set_selection(anchor, position);
        let typed_operator = latex.chars().all(|c| NOT_TARGET_CHARS.contains(c));
        if latex.is_empty() || latex == "\\placeholder{}" || operator || typed_operator {
            return None;
        }
        Some((range.0, range.1, latex))
    }

    /// Insert a catalogue row's template (a toolbar button, a candidate, a shortcut): false when nothing changed, the
    /// selection back where it was.
    pub fn insert_command(&mut self, row: &CatalogueRow) -> bool {
        let before = self.snapshot();
        let (anchor, position) = (self.model.anchor(), self.model.position());
        let previous = if self.model.selection_is_collapsed() && wrapping(row).decorates {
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
