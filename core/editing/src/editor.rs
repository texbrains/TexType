//! The editor: a formula being edited and the keys and text it takes (ui/kernel/src/kernel/editor-mathfield/
//! keyboard-input.ts, mode-editor-math.ts). Every change lays the formula out again, so the geometry the next key reads
//! is current.

use crate::model::{Mode, Model};
use crate::navigation::{self, go_to_stop, Direction};
use crate::selection;
use crate::structures::{left_sibling, FractionOrder};
use std::collections::HashMap;
use std::sync::OnceLock;
use typeset::parse::{AtomId, AtomType, BranchName, ParseMode, Tree};
use typeset::render::EngineSvgOptions;

/// A key as the window reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// a character typed (a printable key)
    Char(char),
    Backspace,
    Delete,
    Tab,
    Enter,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// The style of inserted atoms.
#[derive(Debug, Clone, PartialEq)]
pub enum Styled {
    /// typed: this style where an atom has none, then the typing style
    Typed(typeset::parse::types::Style),
    /// the typing style only
    Plain,
    /// as written (a conversion of letters already typed)
    Preserve,
}

/// What a key asks of the host: its rows are the host's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAction {
    /// Enter outside cases: split the formula's row at the caret
    SplitRow,
    /// & at the top level when rows are written as align: the row's alignment marker
    AlignmentMarker,
}

/// How typing a command ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completion {
    /// the candidate shown (or what was typed)
    AcceptAll,
    /// what was typed, as typed
    Accept,
    /// what was typed is dropped
    Reject,
}

/// Where inserted atoms go relative to the selection (InsertOptions.insertionMode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Insertion {
    ReplaceSelection,
    InsertBefore,
    InsertAfter,
}

/// Where the caret goes after an insertion (InsertOptions.selectionMode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// the first empty slot of what was inserted, else after it
    Placeholder,
    /// after what was inserted
    After,
    /// where it was
    Before,
    /// what was inserted, selected
    Item,
}

pub struct Editor {
    pub model: Model,
    pub options: EngineSvgOptions,
    /// the scripts already left after their first character (a script is left automatically once): by the
    /// branch's start atom
    pub(crate) exited_scripts: Vec<AtomId>,
    /// the candidates of the command being typed: its LaTeX group and the candidates, best first
    pub(crate) completion: Option<(AtomId, Vec<crate::completion::Candidate>)>,
    /// the candidate a Space or Tab accepts
    pub suggestion_index: usize,
    /// the slot each inserted structure fills, so deleting it brings the slot's placeholder back
    pub(crate) slots: std::collections::HashMap<AtomId, crate::delete::StructuralSlot>,
    /// the input judgment's switches
    pub judgment: crate::judge::JudgmentSettings,
    pub(crate) last_judgment: Option<crate::judge::LastJudgment>,
    pub(crate) last_escape: Option<crate::judge::LastEscape>,
    /// the value as last set from outside: a formula not edited since keeps its letters
    pub(crate) unjudged: Option<String>,
    /// multi-line formulas are written as align (Shift+Enter makes aligned, & at the top level is the host's marker);
    /// else gather
    pub align_rows: bool,
    /// which neighbour a typed glyph takes its style from
    pub(crate) style_bias: crate::styling::StyleBias,
    /// the field's own style (a style button with nothing selected)
    pub(crate) default_style: typeset::parse::types::Style,
    /// the style chosen for what is typed next
    pub(crate) typing_style: Option<crate::styling::TypingStyle>,
    /// what the typing style changed on each glyph
    pub(crate) applied: HashMap<AtomId, crate::styling::Applied>,
    pub letter_shape: crate::styling::LetterShape,
    /// the stop a mouse press anchored at, while the button is held
    pub(crate) pressed: Option<usize>,
    /// the open source wrapper: a variant or accent command whose LaTeX box holds its argument while it is typed
    pub(crate) source_wrapper: Option<crate::source_wrapper::SourceWrapper>,
    /// the slot of the placeholder a command typed in the LaTeX box replaces
    pub(crate) pending_command_slot: Option<crate::delete::StructuralSlot>,
    /// a superscript and a subscript are left once their first character is typed (the editor's settings)
    pub auto_exit_superscript: bool,
    pub auto_exit_subscript: bool,
    /// accents are left once their argument is typed (the editor's setting)
    pub auto_exit_accent: bool,
    /// variant wrappers are committed once their argument is typed (the editor's setting)
    pub auto_exit_wrapper: bool,
    /// the undo history, and the clock its steps are timed on
    pub(crate) history: crate::history::History,
    /// the edits made, for the rows' history to take (set: the editor is one of several rows and keeps no history of
    /// its own)
    pub(crate) outbox: Option<
        Vec<(
            crate::history::Snapshot,
            crate::history::Snapshot,
            crate::history::EditKind,
        )>,
    >,
    pub(crate) started: std::time::Instant,
    /// how many candidates a command being typed shows (the setting, 6 to 24)
    pub candidate_count: usize,
    /// Ctrl+G was pressed: the next letter is a Greek letter
    pub(crate) greek_prefix: bool,
    /// the user's history the candidates follow (the host keeps it between sessions)
    pub personal: crate::completion::Personal,
    /// Up or Down found nothing above or below inside the formula (the rows move to the next row)
    pub(crate) vertical_exit: Option<Direction>,
    /// the printable keys typed in a row, each with the state before it (inlineShortcutBuffer)
    pub(crate) shortcut_buffer: Vec<(crate::model::State, Vec<char>)>,
    /// the formula as the run's last key left it: the run goes on only from there (`note_shortcut_run`)
    pub(crate) shortcut_end: Option<crate::history::Snapshot>,
}

/// The kinds of the commands typed as persistent wrappers (variants, accents), by command.
fn wrapper_kinds() -> &'static HashMap<String, String> {
    static KINDS: OnceLock<HashMap<String, String>> = OnceLock::new();
    KINDS.get_or_init(|| {
        serde_json::from_str(include_str!("../data/source-wrapper-kinds.json"))
            .expect("the wrapper kinds are JSON")
    })
}

fn wrapper_targets() -> &'static HashMap<String, String> {
    static TARGETS: OnceLock<HashMap<String, String>> = OnceLock::new();
    TARGETS.get_or_init(|| {
        serde_json::from_str(include_str!("../data/source-wrapper-targets.json"))
            .expect("the wrapper targets are JSON")
    })
}

/// Now, in ms since 1970 (the uses of commands are timed on the wall clock, as today).
pub(crate) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_millis() as u64
}

/// The command a candidate's command is typed as when it is a wrapper (kernelSourceWrapperKind with
/// kernelCanonicalVariantInputCommand).
pub(crate) fn wrapper_command(command: &str) -> Option<String> {
    wrapper_kind(command).is_some().then(|| {
        wrapper_targets()
            .get(command)
            .cloned()
            .unwrap_or_else(|| command.to_string())
    })
}

/// The kind of a wrapper command ("accent", a variant's kind), if it is one.
pub(crate) fn wrapper_kind(command: &str) -> Option<String> {
    let canonical = wrapper_targets()
        .get(command)
        .map_or(command, String::as_str);
    wrapper_kinds()
        .get(command)
        .or_else(|| wrapper_kinds().get(canonical))
        .cloned()
}

/// Whether a command is an accent typed as a wrapper (kernelIsAccentSourceCommand).
pub(crate) fn is_accent_source(command: &str) -> bool {
    let canonical = wrapper_targets()
        .get(command)
        .map_or(command, String::as_str);
    wrapper_kinds()
        .get(command)
        .or_else(|| wrapper_kinds().get(canonical))
        .is_some_and(|k| k == "accent")
}

/// A big operator's limits (kernelIsBoundedOperatorParent): its scripts are not left automatically.
pub(crate) fn is_bounded_operator(tree: &Tree, parent: AtomId) -> bool {
    let op = |a: AtomId| {
        matches!(
            tree.atom(a).type_,
            Some(AtomType::Mop | AtomType::Operator | AtomType::ExtensibleSymbol)
        )
    };
    if op(parent) {
        return true;
    }
    if !tree.is(parent, AtomType::Subsup) {
        return false;
    }
    left_sibling(tree, parent).is_some_and(|b| op(b) || tree.is(b, AtomType::Error))
}

impl Editor {
    /// A formula to edit, laid out, the caret at its end.
    pub fn from_latex(latex: &str, options: EngineSvgOptions) -> Result<Editor, String> {
        let mut model = Model::from_latex(latex, FractionOrder::default())?;
        // the field's value is inserted as LaTeX into the empty root, which keeps it as written
        if !latex.is_empty() && model.tree.is(model.root, AtomType::Root) {
            let root = model.root;
            model.tree.atom_mut(root).verbatim_latex = Some(latex.to_string());
        }
        model.lay_out(&options)?;
        let unjudged = Some(model.latex());
        let mut editor = Editor {
            model,
            options,
            exited_scripts: Vec::new(),
            completion: None,
            suggestion_index: 0,
            slots: Default::default(),
            judgment: Default::default(),
            last_judgment: None,
            last_escape: None,
            unjudged,
            align_rows: false,
            style_bias: Default::default(),
            default_style: Default::default(),
            typing_style: None,
            applied: HashMap::new(),
            letter_shape: Default::default(),
            shortcut_buffer: Vec::new(),
            shortcut_end: None,
            greek_prefix: false,
            personal: Default::default(),
            candidate_count: 6,
            history: Default::default(),
            outbox: None,
            vertical_exit: None,
            started: std::time::Instant::now(),
            pressed: None,
            source_wrapper: None,
            pending_command_slot: None,
            auto_exit_superscript: true,
            auto_exit_subscript: true,
            auto_exit_accent: true,
            auto_exit_wrapper: true,
        };
        let stops = crate::stops::allowed_stops(&editor.model);
        if let Some(&last) = stops.last() {
            go_to_stop(&mut editor.model, last);
        }
        Ok(editor)
    }

    /// Replace the whole formula (setValue): the caret after it, in math.
    pub fn set_value(&mut self, latex: &str) {
        self.replace_value(latex)
            .expect("the editor's own LaTeX parses");
    }

    /// Replace the whole formula with LaTeX from outside (a paste, rows joined); an error leaves the formula as it was.
    pub fn replace_value(&mut self, latex: &str) -> Result<(), String> {
        let fraction_order = self.model.fraction_order;
        let mut model = Model::from_latex(latex, fraction_order)?;
        if !latex.is_empty() && model.tree.is(model.root, AtomType::Root) {
            let root = model.root;
            model.tree.atom_mut(root).verbatim_latex = Some(latex.to_string());
        }
        self.model = model;
        // keys typed before the formula was replaced never combine with later ones into a shortcut
        self.shortcut_buffer.clear();
        self.source_wrapper = None;
        self.completion = None;
        self.pending_command_slot = None;
        self.applied.clear();
        self.slots.clear();
        self.exited_scripts.clear();
        self.relayout();
        let last = self.model.last_offset();
        self.model.set_selection(last, last);
        self.unjudged = Some(self.model.latex());
        Ok(())
    }

    pub(crate) fn relayout(&mut self) {
        self.model.refresh_offsets();
        // a formula the engine cannot lay out keeps its last geometry
        let _ = self.model.lay_out(&self.options);
    }

    /// A key, as the editor's field takes it: keys that move, edit or start a command; a printable key types its
    /// character.
    pub fn key(&mut self, key: Key, m: Modifiers) -> Option<HostAction> {
        // Ctrl+G then a letter: a Greek letter (Escape takes the prefix back; another key goes on as itself)
        if std::mem::take(&mut self.greek_prefix) {
            match key {
                Key::Escape => return None,
                Key::Char(c) if !m.ctrl && !m.alt && self.greek_key(c, m.shift) => return None,
                _ => {}
            }
        }
        if key == Key::Char('g') && m.ctrl && !m.shift && !m.alt && self.latex_group().is_none() {
            self.greek_prefix = true;
            self.completion = None;
            return None;
        }
        // Ctrl+Z undoes, Ctrl+Y and Ctrl+Shift+Z redo
        if m.ctrl && !m.alt {
            match key {
                Key::Char('z' | 'Z') if !m.shift => {
                    self.undo();
                    return None;
                }
                Key::Char('z' | 'Z') | Key::Char('y' | 'Y') => {
                    self.redo();
                    return None;
                }
                _ => {}
            }
        }
        let before = self.snapshot();
        let kind = match key {
            Key::Backspace => crate::history::EditKind::DeleteBackward,
            Key::Delete => crate::history::EditKind::DeleteForward,
            _ if self.model.selection_is_collapsed() => crate::history::EditKind::Insert,
            _ => crate::history::EditKind::Replace,
        };
        let outcome = self.apply_key(key, m);
        self.record(before, kind);
        outcome
    }

    /// Text an input method committed (onInput without a key): typed as it is, one step of the history.
    pub fn commit_text(&mut self, text: &str) {
        let before = self.snapshot();
        self.text(text);
        if self.model.mode() != Mode::Latex {
            self.selection_changed();
        }
        if self.model.selection_is_collapsed() {
            self.judge_input(false);
        }
        self.record(before, crate::history::EditKind::Composition);
        self.relayout();
    }

    pub(crate) fn shortcut_buffer_clear(&mut self) {
        self.shortcut_buffer.clear();
    }

    /// The formula and selection now.
    pub(crate) fn snapshot(&self) -> crate::history::Snapshot {
        crate::history::Snapshot {
            latex: self.model.latex(),
            anchor: self.model.anchor(),
            position: self.model.position(),
        }
    }

    /// An edit since `before` goes into the history.
    pub(crate) fn record(
        &mut self,
        before: crate::history::Snapshot,
        kind: crate::history::EditKind,
    ) {
        let after = self.snapshot();
        if let Some(outbox) = &mut self.outbox {
            if before.latex != after.latex {
                outbox.push((before, after, kind));
            }
            return;
        }
        let now = self.started.elapsed().as_millis() as u64;
        self.history.record(before, after, kind, false, now);
    }

    /// Back to the formula and selection before the last step; false when there is none.
    pub fn undo(&mut self) -> bool {
        let Some(state) = self.history.undo() else {
            return false;
        };
        self.restore(state);
        true
    }

    /// Forward again; false when there is nothing undone.
    pub fn redo(&mut self) -> bool {
        let Some(state) = self.history.redo() else {
            return false;
        };
        self.restore(state);
        true
    }

    pub(crate) fn restore(&mut self, state: crate::history::Snapshot) {
        self.set_value(&state.latex);
        let last = self.model.last_offset();
        self.model
            .set_selection(state.anchor.min(last), state.position.min(last));
    }

    pub(crate) fn apply_key(&mut self, key: Key, m: Modifiers) -> Option<HostAction> {
        // the atom at the caret before the key: its row is judged after it if the key took the caret elsewhere
        let left = self.model.at(self.model.position());
        let generation = self.model.generation;
        // Enter and & are decided first (the editor's row keys): rows, columns and alignment points
        if let Some(outcome) = self.row_key(key, m) {
            if self.model.selection_is_collapsed() {
                self.judge_input(false);
            }
            return outcome;
        }
        if self.judge_key(key, m) {
            self.shortcut_buffer.clear();
        } else {
            match key {
                Key::Char(_) => {}
                Key::Backspace if self.model.mode() == Mode::Math => {
                    self.shortcut_buffer.pop();
                }
                Key::Backspace => {}
                _ => self.shortcut_buffer.clear(),
            }
            let mode_before = self.model.mode();
            self.handle_key(key, m);
            // what was typed moved the caret: the mode follows it (a space typed into a text run is text)
            if matches!(key, Key::Char(_))
                && mode_before != Mode::Latex
                && self.model.mode() != Mode::Latex
            {
                self.selection_changed();
            }
            // a command (a move, Tab, Delete) or a selection resets the field's own style
            let command = !matches!(key, Key::Char(_) | Key::Backspace);
            if !self.model.selection_is_collapsed() || command {
                self.default_style = typeset::parse::types::Style::new();
            }
            if !self.model.selection_is_collapsed() {
                self.shortcut_buffer.clear();
            }
        }
        // a caret move finishes the word it leaves (the field's selection-change hook)
        // (a letter only goes on with the word being typed, which is judged once finished)
        let letter = matches!(key, Key::Char(c) if c.is_alphabetic());
        if self.model.selection_is_collapsed() && !letter {
            self.judge_input(false);
        }
        if let Some(atom) = left.filter(|_| self.model.generation == generation) {
            self.judge_left_row(atom);
        }
        self.note_shortcut_run();
        None
    }

    /// The keys typed in math one after another make a run, whose end can be a symbol sequence (`->`, `\\`) that
    /// `inline_shortcut` puts back to the state before its first key. The run ends when the formula leaves math (a
    /// backslash starts a command), and it holds only while the formula is as its last key left it: a candidate picked,
    /// a button, a paste or a click in between end it too. (Kept across a command, the `\` that started `\int` and the
    /// next `\` made `\\`, and `\int` went back to the state before it as `\backslash`: the owner's video, 12-09.)
    fn note_shortcut_run(&mut self) {
        if self.model.mode() == Mode::Math && !self.shortcut_buffer.is_empty() {
            self.shortcut_end = Some(self.snapshot());
        } else {
            self.shortcut_buffer.clear();
            self.shortcut_end = None;
        }
    }

    /// Whether the formula is still as the run's last key left it (`note_shortcut_run`).
    pub(crate) fn shortcut_run_holds(&self) -> bool {
        self.shortcut_end.as_ref() == Some(&self.snapshot())
    }

    /// Enter and & where they edit rows or columns (rowKeys.ts with keys.ts): Some when the key was used, with what
    /// the host does for it (its rows are the host's).
    pub(crate) fn row_key(&mut self, key: Key, m: Modifiers) -> Option<Option<HostAction>> {
        let plain = !m.ctrl && !m.alt;
        let raw_latex = self.latex_group().is_some();
        match key {
            Key::Enter => {
                let action = crate::arrays::enter_action(&self.model, m.shift, plain, raw_latex);
                let outcome = match action {
                    crate::arrays::EnterAction::Complete => return None,
                    crate::arrays::EnterAction::SplitRow => Some(HostAction::SplitRow),
                    crate::arrays::EnterAction::RowBreak => {
                        let environment = if self.align_rows {
                            "aligned"
                        } else {
                            "gathered"
                        };
                        crate::arrays::insert_row_break(&mut self.model, environment);
                        None
                    }
                    crate::arrays::EnterAction::CaseRow => {
                        crate::arrays::add_row_after(&mut self.model);
                        None
                    }
                };
                self.shortcut_buffer.clear();
                self.relayout();
                Some(outcome)
            }
            Key::Char('&') if self.model.mode() != Mode::Latex => {
                use crate::arrays::AmpersandAction;
                let done = match crate::arrays::ampersand_action(
                    &self.model,
                    plain,
                    raw_latex,
                    self.align_rows,
                ) {
                    AmpersandAction::AlignmentMarker => {
                        return Some(Some(HostAction::AlignmentMarker))
                    }
                    AmpersandAction::AlignmentPoint => {
                        crate::arrays::insert_alignment_point(&mut self.model)
                    }
                    AmpersandAction::NextColumn => {
                        let before = (
                            self.model.latex(),
                            self.model.anchor(),
                            self.model.position(),
                        );
                        crate::arrays::next_column(&mut self.model);
                        (
                            self.model.latex(),
                            self.model.anchor(),
                            self.model.position(),
                        ) != before
                    }
                    AmpersandAction::Character => false,
                };
                if !done {
                    return None;
                }
                self.shortcut_buffer.clear();
                self.relayout();
                Some(None)
            }
            _ => None,
        }
    }

    pub(crate) fn handle_key(&mut self, key: Key, m: Modifiers) {
        use navigation::{move_horizontal, move_to_slot_edge, tab, vertical};
        let dir = |forward: bool| {
            if forward {
                Direction::Forward
            } else {
                Direction::Back
            }
        };
        if self.model.mode() == Mode::Latex {
            let plain = !m.shift && !m.ctrl && !m.alt;
            // Tab commits an open wrapper (when no candidates show), else it accepts as Space does
            let key = match key {
                Key::Tab if self.source_wrapper.is_some() && !self.candidates_showing() => {
                    Key::Enter
                }
                Key::Tab => Key::Char(' '),
                k => k,
            };
            let in_wrapper = self
                .source_wrapper
                .as_ref()
                .is_some_and(|w| Some(w.group) == self.latex_group());
            match key {
                Key::Enter if self.source_wrapper.is_some() => {
                    self.commit_source_wrapper(false, false);
                    self.relayout();
                    return;
                }
                // Space in a wrapper takes the candidate into it, and commits a simple command
                Key::Char(' ') if in_wrapper && plain => {
                    self.accept_wrapper_completion();
                    let content = self.wrapper_content().unwrap_or_default();
                    if self.wrapper_auto_exit()
                        && (content.chars().count() == 1 || Self::simple_command(&content))
                    {
                        self.commit_source_wrapper(false, false);
                    }
                    self.relayout();
                    return;
                }
                _ => {}
            }
            match key {
                // ↑ and ↓ go through the candidates; ← and → too while they show (they stand side by side)
                Key::Up | Key::Down => return self.step_suggestion(key == Key::Down),
                Key::Left | Key::Right if plain && self.candidates_showing() => {
                    return self.step_suggestion(key == Key::Right)
                }
                Key::Enter => {
                    self.complete(Completion::AcceptAll);
                    return;
                }
                _ => {}
            }
        }
        match key {
            Key::Left | Key::Right => {
                let d = dir(key == Key::Right);
                if m.shift {
                    selection::extend(&mut self.model, d);
                } else {
                    move_horizontal(&mut self.model, d);
                }
            }
            Key::Up | Key::Down => {
                if let navigation::Outcome::Exit(d) =
                    vertical(&mut self.model, dir(key == Key::Down), m.shift)
                {
                    self.vertical_exit = Some(d);
                }
            }
            Key::Home | Key::End => {
                move_to_slot_edge(&mut self.model, dir(key == Key::End), true);
            }
            Key::Tab if self.model.mode() == Mode::Latex => {
                // Tab while a command is typed accepts it, as Space does
                self.complete(Completion::AcceptAll);
                return;
            }
            Key::Tab => {
                // Tab in the last cell adds a row
                let forward = !m.shift;
                tab(&mut self.model, dir(forward), &mut |model| {
                    forward && crate::arrays::tab_add_row(model)
                });
                self.relayout();
            }
            Key::Char(c) => {
                if self.model.mode() == Mode::Latex {
                    // while candidates show, 1-9 pick one on the page of nine holding the current one (as an input
                    // method does); a digit with no candidate is used up
                    if let Some(d) = c
                        .to_digit(10)
                        .filter(|&d| d > 0 && !m.ctrl && !m.alt && self.candidates_showing())
                    {
                        let count = self.completion.as_ref().map_or(0, |(_, c)| c.len());
                        let index =
                            self.suggestion_index - self.suggestion_index % 9 + d as usize - 1;
                        if index < count {
                            self.suggestion_index = index;
                            self.complete(Completion::AcceptAll);
                        }
                        return;
                    }
                    if c == ' ' {
                        self.complete(Completion::AcceptAll);
                    } else {
                        self.text(&c.to_string());
                        if c == '}' && self.command_arguments_closed() {
                            self.complete(Completion::AcceptAll);
                        }
                    }
                    return;
                }
                // a backslash starts a command, before any convenience sees it (the word before it was finished by
                // the judgment, `judge_key`); it is never a key of a symbol sequence
                if c == '\\' {
                    self.switch_to_latex("\\");
                    return;
                }
                if self.model.mode() == Mode::Math && self.inline_shortcut(c) {
                    return;
                }
                // after Space, what is typed takes the field's own style, not its neighbour's
                if self.model.mode() == Mode::Math && c == ' ' {
                    self.style_bias = crate::styling::StyleBias::None;
                }
                // a fence key makes or closes a pair (smart fences)
                if self.model.mode() == Mode::Math && self.smart_fence(c) {
                    return;
                }
                self.text(&c.to_string());
                return;
            }
            Key::Backspace | Key::Delete => {
                let latex = self.model.mode() == Mode::Latex;
                if latex {
                    self.remove_suggestions();
                }
                if key == Key::Backspace {
                    self.delete_backward();
                } else {
                    self.delete_forward();
                }
                if latex && self.latex_group().is_some() {
                    self.update_completion();
                }
            }
            Key::Enter | Key::Escape => {}
        }
        self.selection_changed();
    }

    /// After the caret moved (onSelectionDidChange): leaving the command being typed accepts it as typed; the input
    /// mode follows the caret (text between two characters of a text run, math elsewhere).
    pub(crate) fn selection_changed(&mut self) {
        // a wrapper the caret left is finished where it is
        self.finalize_wrapper_on_exit();
        if !self.model.selection_is_collapsed() {
            return;
        }
        let pos = self.model.position();
        let Some(group) = self.latex_group() else {
            return;
        };
        let body = self.model.tree.branch_atoms(group, BranchName::Body);
        let first = self.model.offset_of(body[0]).expect("an atom");
        let last = self
            .model
            .offset_of(*body.last().expect("atoms"))
            .expect("an atom");
        let cursor = self.model.at(pos).expect("an atom");
        if pos < first || pos > last {
            self.complete(Completion::Accept);
            self.model.refresh_offsets();
            if let Some(o) = self.model.offset_of(cursor) {
                self.model.set_selection(o, o);
            }
            return;
        }
        // at the edge of the group: inside it
        let sibling = self.model.at(pos + 1);
        if sibling.is_some_and(|s| {
            self.model.tree.is(s, AtomType::First)
                && self.model.tree.atom(s).mode == ParseMode::Latex
        }) {
            self.model.set_selection(pos + 1, pos + 1);
        } else if sibling.is_none_or(|s| self.model.tree.atom(s).mode != ParseMode::Latex) {
            self.model.set_selection(pos - 1, pos - 1);
        }
    }
}
