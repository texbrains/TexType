//! The input judgment while typing (ui/kernel/src/kernel/editor-mathfield/keyboard-input.ts, kernelJudgeKeystroke and
//! its helpers): a key that finishes a typed word sets it upright (sin x, km, dx); the confirm-escape key (Space)
//! turns the name before the caret into its command (alpha -> \alpha); Backspace right after either takes it back.

use crate::editor::{After, Editor, Insertion, Key, Modifiers, Styled};
use crate::judgment::{self, Options};
use crate::model::{Mode, Model};
use crate::restore::{capture_caret, restore_caret};
use crate::structures::left_sibling;
use typeset::parse::{AtomId, AtomType, ParseMode};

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
        if self.model.mode != Mode::Math || !self.model.selection_is_collapsed() {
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
        self.set_judged_value(&after);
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
        self.set_judged_value(&last.revert);
        true
    }

    /// The confirm-escape key: the name the plain letters before the caret end with becomes its command
    /// (kernelEscapeAtCaret). A template leaves the caret in its first slot.
    fn escape_at_caret(&mut self) -> bool {
        if self.model.mode != Mode::Math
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
        if self.model.mode != Mode::Math {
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
