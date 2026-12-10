//! The input judgment while typing (ui/kernel/src/kernel/editor-mathfield/keyboard-input.ts, kernelJudgeKeystroke and
//! its helpers): a key that finishes a typed word sets it upright (sin x, km, dx); the confirm-escape key (Space)
//! turns the name before the caret into its command (alpha -> \alpha); Backspace right after either takes it back.

use crate::editor::{After, Editor, Insertion, Key, Modifiers, Styled};
use crate::judgment::{self, Options};
use crate::model::{Mode, Model};
use crate::restore::{capture_caret, restore_caret};
use crate::structures::{left_sibling, slot_atoms, slot_items, slot_of, Slot};
use typeset::parse::serialize::{atom_serialize, serialize_atoms, supsub_to_latex, ToLatexOptions};
use typeset::parse::{
    parse_latex, AtomId, AtomKind, AtomType, BranchName, Context, ParseLatexOptions, ParseMode,
    Tree,
};

/// The last upright conversion: the value it gave, the same judgment reverted, and the caret after it.
pub(crate) struct LastJudgment {
    after: String,
    revert: String,
    position: usize,
}

/// The last quick escape: the value and selection after it, where it went and what it replaced.
pub(crate) struct LastEscape {
    value: String,
    position: usize,
    anchor: usize,
    from: usize,
    length: usize,
    typed: String,
}

/// The editor's two switches (automatic upright typography, quick escapes); both on by default.
#[derive(Debug, Clone, Copy)]
pub struct JudgmentSettings {
    pub upright: bool,
    pub escapes: bool,
}

impl Default for JudgmentSettings {
    fn default() -> Self {
        JudgmentSettings {
            upright: true,
            escapes: true,
        }
    }
}

fn is_ascii_letter(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.len() == 1 && v.as_bytes()[0].is_ascii_alphabetic())
}

/// A Latin letter typed in the default math style (kernelIsPlainLetter).
fn is_plain_letter(model: &Model, atom: AtomId) -> bool {
    let a = model.tree.atom(atom);
    let variant = a.style.str("variant");
    a.type_ == Some(AtomType::Mord)
        && a.mode == ParseMode::Math
        && is_ascii_letter(a.value.as_deref())
        && variant.is_none_or(|v| v == "normal")
        && !a.style.has("variantStyle")
}

/// The plain (italic) Latin letters right before the caret.
fn word_before_caret(model: &Model) -> String {
    let mut text = String::new();
    let mut atom = model.at(model.position());
    while let Some(a) = atom.filter(|&a| is_plain_letter(model, a)) {
        text.insert_str(0, model.tree.atom(a).value.as_deref().expect("a letter"));
        atom = left_sibling(&model.tree, a);
    }
    text
}

/// The Latin letters right before the caret in any style (km stays km when it only turns upright).
fn letters_before_caret(model: &Model) -> String {
    let mut text = String::new();
    let mut atom = model.at(model.position());
    while let Some(a) = atom.filter(|&a| {
        model.tree.atom(a).type_ == Some(AtomType::Mord)
            && is_ascii_letter(model.tree.atom(a).value.as_deref())
    }) {
        text.insert_str(0, model.tree.atom(a).value.as_deref().expect("a letter"));
        atom = left_sibling(&model.tree, a);
    }
    text
}

/// The atom is a digit, or a space right after one (30 deg).
fn follows_number(model: &Model, atom: Option<AtomId>) -> bool {
    let is_digit = |c: Option<AtomId>| {
        c.is_some_and(|c| {
            let a = model.tree.atom(c);
            a.mode == ParseMode::Math
                && a.value
                    .as_deref()
                    .is_some_and(|v| v.len() == 1 && v.as_bytes()[0].is_ascii_digit())
        })
    };
    if is_digit(atom) {
        return true;
    }
    atom.is_some_and(|a| {
        let at = model.tree.atom(a);
        let space = at.type_ == Some(AtomType::Space)
            || at.value.as_deref() == Some(" ")
            || at.command == "\\ ";
        space && is_digit(left_sibling(&model.tree, a))
    })
}

/// The row the caret is in, and how to find it from the formula's root: for each structure on the way down, its slot
/// and its place among the structures of that slot.
struct CaretRow {
    slot: Slot,
    path: Vec<(Slot, usize)>,
}

/// Whether an atom is still in the formula (its ancestors reach the root).
fn attached(model: &Model, atom: AtomId) -> bool {
    let mut at = atom;
    while let Some(parent) = model.tree.atom(at).parent {
        at = parent;
    }
    at == model.root
}

/// An atom that holds other atoms: a fraction, a root, an array, an atom with scripts.
fn is_structure(tree: &Tree, atom: AtomId) -> bool {
    matches!(tree.atom(atom).kind, AtomKind::Array(_)) || !tree.children(atom).is_empty()
}

fn structures_in(tree: &Tree, slot: Slot) -> Vec<AtomId> {
    slot_items(tree, slot)
        .into_iter()
        .filter(|&a| is_structure(tree, a))
        .collect()
}

fn caret_row(model: &Model) -> Option<CaretRow> {
    row_of(model, model.at(model.position())?)
}

/// The row an atom is in, found from the root as `caret_row` finds the caret's.
fn row_of(model: &Model, atom: AtomId) -> Option<CaretRow> {
    let tree = &model.tree;
    let slot = slot_of(tree, atom)?;
    let mut path = Vec::new();
    let mut owner = slot.owner;
    while let Some(above) = slot_of(tree, owner) {
        let index = structures_in(tree, above)
            .iter()
            .position(|&s| s == owner)?;
        path.push((above, index));
        owner = above.owner;
    }
    path.reverse();
    Some(CaretRow { slot, path })
}

/// The same row in another reading of the formula (the judged one): the same structures, followed by their places.
fn follow_row(model: &Model, row: &CaretRow, other: &Model) -> Option<Slot> {
    let mut owner = other.root;
    if model.tree.atom(model.root).type_ != other.tree.atom(owner).type_ {
        return None;
    }
    for &(slot, index) in &row.path {
        let at = Slot {
            owner,
            key: slot.key,
        };
        let mine = structures_in(&model.tree, slot)[index];
        owner = *structures_in(&other.tree, at).get(index)?;
        let (a, b) = (model.tree.atom(mine), other.tree.atom(owner));
        if a.type_ != b.type_
            && !(is_script_base(&model.tree, mine) && is_script_base(&other.tree, owner))
        {
            return None;
        }
    }
    Some(Slot {
        owner,
        key: row.slot.key,
    })
}

/// An atom whose only branches are its scripts (x^2, \sin_n): the word judged in it is its own, its scripts not.
fn is_script_base(tree: &Tree, atom: AtomId) -> bool {
    !matches!(tree.atom(atom).kind, AtomKind::Array(_))
        && BranchName::NAVIGATION.iter().all(|&n| {
            matches!(n, BranchName::Superscript | BranchName::Subscript)
                || tree.branch(atom, n).is_none()
        })
}

/// The LaTeX of a structure of the caret's row: the formula's own, but a script base as judged with its own scripts.
fn structure_latex(
    live: &Tree,
    mine: AtomId,
    other: &Tree,
    judged: AtomId,
    options: &ToLatexOptions,
) -> Option<String> {
    if !(is_script_base(live, mine) && is_script_base(other, judged)) {
        return (live.atom(mine).type_ == other.atom(judged).type_)
            .then(|| serialize_atoms(live, &[mine], options));
    }
    let whole = atom_serialize(other, judged, options);
    let base = whole.strip_suffix(&supsub_to_latex(other, judged, options))?;
    Some(format!("{base}{}", supsub_to_latex(live, mine, options)))
}

impl Editor {
    /// Replace the formula by judged LaTeX; the caret follows its atom, or goes after the conversion that replaced it.
    fn set_judged_value(&mut self, latex: &str) {
        let caret = capture_caret(&self.model);
        self.set_value(latex);
        restore_caret(&mut self.model, &caret);
    }

    /// The judgment over LaTeX that came from outside the keys (a paste: normalizeCompletedUprightDisplay): upright
    /// letters and units, no quick escapes; the caret kept.
    pub(crate) fn judge_pasted(&mut self) {
        let before = self.model.latex();
        let options = Options {
            upright: self.judgment.upright,
            ..Options::default()
        };
        let after = judgment::apply(&before, options);
        if after != before {
            self.set_judged_value(&after);
        }
    }

    /// The automatic judgment over the whole formula (kernelJudgeInput); `finishing`: the word at the caret is
    /// finished too. Returns whether the formula changed.
    pub(crate) fn judge_input(&mut self, finishing: bool) -> bool {
        if self.model.mode() != Mode::Math || !self.model.selection_is_collapsed() {
            return false;
        }
        let options = Options {
            upright: self.judgment.upright,
            typed: true,
            defer_letter_runs: !finishing && !word_before_caret(&self.model).is_empty(),
            ..Options::default()
        };
        let before = self.model.latex();
        // a formula not edited since it was set keeps its letters as they are
        if self.unjudged.as_deref() == Some(before.as_str()) {
            return false;
        }
        let after = judgment::apply(&before, options);
        if after == before {
            return false;
        }
        let revert = judgment::apply(
            &before,
            Options {
                revert: true,
                ..options
            },
        );
        let Some(row) = caret_row(&self.model) else {
            return false;
        };
        if !self.judge_row(&after, row) {
            return false;
        }
        self.last_judgment = Some(LastJudgment {
            after: self.model.latex(),
            revert,
            position: self.model.position(),
        });
        true
    }

    /// Backspace right after a conversion restores the typed word, marked explicit (\mathit).
    fn revert_last_judgment(&mut self) -> bool {
        let Some(last) = self.last_judgment.take() else {
            return false;
        };
        if !self.model.selection_is_collapsed()
            || self.model.latex() != last.after
            || self.model.position() != last.position
        {
            return false;
        }
        match caret_row(&self.model) {
            Some(row) => self.judge_row(&last.revert, row),
            None => false,
        }
    }

    /// After a key that took the caret into another row (`^`, `_`, an arrow), the row it left: the word the key
    /// finished there is judged in that row (the caret's own row is judged by `judge_input`). `atom` was at the caret
    /// before the key. True when the row changed.
    pub(crate) fn judge_left_row(&mut self, atom: AtomId) -> bool {
        if !attached(&self.model, atom) {
            return false;
        }
        let (Some(row), Some(caret)) = (row_of(&self.model, atom), caret_row(&self.model)) else {
            return false;
        };
        if row.slot == caret.slot {
            return false;
        }
        let before = self.model.latex();
        if self.unjudged.as_deref() == Some(before.as_str()) {
            return false;
        }
        let options = Options {
            upright: self.judgment.upright,
            typed: true,
            ..Options::default()
        };
        let after = judgment::apply(&before, options);
        after != before && self.judge_row(&after, row)
    }

    /// The judgment applied where the user typed (decided 2026-12-09, plan A): `judged` is the whole formula judged (the
    /// judgment needs the words' surroundings: a subscript, the exponent of e, `\frac{d}{dx}`), but only `row` (the
    /// caret's, or the one a key just left) takes it. The structures in that row (fractions, scripts, roots) keep their own content; a word
    /// carrying scripts may still become a name (sin^2 -> \sin^2) with its scripts as they were. The rest of the
    /// formula, and the editor's state about it (scripts left, wrappers), stays as it is. False when nothing changed or
    /// the judged formula's structures do not pair with the formula's (then nothing is applied).
    fn judge_row(&mut self, judged: &str, row: CaretRow) -> bool {
        let Ok(judged_model) = Model::from_latex(judged, self.model.fraction_order) else {
            return false;
        };
        let Some(judged_row) = follow_row(&self.model, &row, &judged_model) else {
            return false;
        };
        let (live, other) = (&self.model.tree, &judged_model.tree);
        let live_items = slot_items(live, row.slot);
        let judged_items = slot_items(other, judged_row);
        let live_structures: Vec<AtomId> = live_items
            .iter()
            .copied()
            .filter(|&a| is_structure(live, a))
            .collect();
        let judged_structures = judged_items
            .iter()
            .filter(|&&a| is_structure(other, a))
            .count();
        if judged_structures != live_structures.len() {
            return false;
        }
        let options = ToLatexOptions::new("math");
        let mut parts = Vec::new();
        let mut run = Vec::new();
        let mut structures = live_structures.iter();
        for &a in &judged_items {
            if !is_structure(other, a) {
                run.push(a);
                continue;
            }
            parts.push(serialize_atoms(other, &std::mem::take(&mut run), &options));
            let mine = *structures.next().expect("paired above");
            match structure_latex(live, mine, other, a, &options) {
                Some(latex) => parts.push(latex),
                None => return false,
            }
        }
        parts.push(serialize_atoms(other, &run, &options));
        let latex = parts.iter().fold(String::new(), |all, part| {
            crate::rows::join_latex(&all, part)
        });
        if latex == serialize_atoms(live, &live_items, &options) {
            return false;
        }
        let caret = capture_caret(&self.model);
        let m = &mut self.model;
        let first = slot_atoms(&m.tree, row.slot)[0];
        for &a in &live_items {
            m.tree.remove_child(row.slot.owner, a);
        }
        let tree = std::mem::take(&mut m.tree);
        let (tree, atoms) = parse_latex(
            tree,
            &latex,
            ParseLatexOptions {
                context: Some(Context::default_context()),
                parse_mode: ParseMode::Math,
                ..ParseLatexOptions::default()
            },
        );
        m.tree = tree;
        m.tree.add_children_after(row.slot.owner, &atoms, first);
        m.refresh_offsets();
        restore_caret(&mut self.model, &caret);
        self.relayout();
        true
    }

    /// The confirm-escape key: the name the plain letters before the caret end with becomes its command
    /// (kernelEscapeAtCaret). A template leaves the caret in its first slot.
    fn escape_at_caret(&mut self) -> bool {
        if self.model.mode() != Mode::Math
            || !self.model.selection_is_collapsed()
            || !self.judgment.escapes
        {
            return false;
        }
        let letters = word_before_caret(&self.model);
        if letters.is_empty() {
            return false;
        }
        let end = self.model.position();
        let count = letters.chars().count();
        let before_word = self.model.at(end - count);
        let Some((length, latex)) =
            judgment::escape_word_at_end(&letters, follows_number(&self.model, before_word))
        else {
            return false;
        };
        let from = end - length;
        let typed: String = letters.chars().skip(count - length).collect();
        let last_offset_before = self.model.last_offset();
        self.model.set_selection(from, end);
        self.insert(
            &latex,
            Insertion::ReplaceSelection,
            After::Placeholder,
            Styled::Preserve,
        );
        self.last_escape = Some(LastEscape {
            value: self.model.latex(),
            position: self.model.position(),
            anchor: self.model.anchor(),
            from,
            length: self.model.last_offset() + length - last_offset_before,
            typed,
        });
        true
    }

    /// Backspace right after a quick escape restores the letters it replaced, as long as nothing changed since.
    fn revert_last_escape(&mut self) -> bool {
        let Some(last) = self.last_escape.take() else {
            return false;
        };
        let m = &self.model;
        if m.latex() != last.value || m.position() != last.position || m.anchor() != last.anchor {
            return false;
        }
        self.model.set_selection(last.from, last.from + last.length);
        self.insert(
            &last.typed,
            Insertion::ReplaceSelection,
            After::After,
            Styled::Preserve,
        );
        true
    }

    /// Called for every key before it is handled (kernelJudgeKeystroke). Returns true when the key was used up: the
    /// confirm-escape key that escaped a name, the Backspace that reverted an escape or a conversion, or the Space that
    /// finished a word that became a function name.
    pub(crate) fn judge_key(&mut self, key: Key, m: Modifiers) -> bool {
        if self.model.mode() != Mode::Math {
            return false;
        }
        if key == Key::Backspace {
            return self.revert_last_escape() || self.revert_last_judgment();
        }
        self.last_judgment = None;
        self.last_escape = None;
        let space = key == Key::Char(' ');
        if space && !m.shift && !m.ctrl && !m.alt && self.escape_at_caret() {
            return true;
        }
        if m.ctrl || m.alt {
            return false;
        }
        if matches!(key, Key::Char(c) if c.is_ascii_alphabetic()) || key == Key::Delete {
            return false;
        }
        let word_before = word_before_caret(&self.model);
        if !self.judge_input(true) {
            return false;
        }
        // The word became a function name (sin x): the Space that finished it is not inserted. A unit keeps its
        // letters (3 km h) and its Space.
        if word_before.is_empty() || letters_before_caret(&self.model).ends_with(&word_before) {
            return false;
        }
        space
    }
}
