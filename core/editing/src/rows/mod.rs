//! The formula rows (ui/editor/src/editor: MathEditor, rowStructure, rowKeys, rowEdits, rowsSelection): one editor per
//! row, the active row, the selection across rows, and one undo history for all of them. Ported from the TypeScript
//! rows editor; the window sends events and draws each row where `layout` puts it.
//!
//! - `structure`: rows split, joined, added and removed; Up and Down into the next row;
//! - `across`: the selection across rows (each end at the top level of its formula), deleting and replacing it;
//! - `keys`: the keys the rows take before a row's formula does;
//! - `layout`: where each row and its formula stand;
//! - `pointer`: presses, drags across rows, Shift+press;
//! - `drag`: a selection dragged to another place, moved or copied;
//! - `clipboard`: copy, cut and paste;
//! - `source`: the rows as LaTeX source, and the source's text applied to them as it is typed.

mod across;
mod clipboard;
mod drag;
mod keys;
pub mod layout;
mod pointer;
mod source;
mod structure;

use crate::editor::Editor;
use crate::history::{EditKind, History, Snapshot, Step};
use typeset::render::EngineSvgOptions;

pub use across::Across;
pub use clipboard::{Copied, Pasted, ROWS_TYPE};
pub use keys::ALIGNMENT_MARKER;
pub use layout::{Metrics, RowFrame};
pub use source::SourceDraft;
pub(crate) use structure::single_environment;

/// A row's own id: kept through edits, so the history and the window know a row again.
pub type RowId = u64;

/// How a row is written in the LaTeX source (FormulaLineMode): set off on its own, or in the running text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RowMode {
    #[default]
    Display,
    Inline,
}

/// How a display row is written (FormulaDisplayStyle); `Default` follows the format profile.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DisplayStyle {
    #[default]
    Default,
    DoubleDollar,
    Bracket,
    Equation,
    EquationStar,
}

pub struct Row {
    pub id: RowId,
    pub editor: Editor,
    pub mode: RowMode,
    pub display: DisplayStyle,
}

/// A place in the rows: a row (by index) and a stop in its formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub row: usize,
    pub offset: usize,
}

/// What every row's editor is set to.
#[derive(Clone)]
pub struct RowSettings {
    pub options: EngineSvgOptions,
    pub judgment: crate::judge::JudgmentSettings,
    pub align_rows: bool,
    pub auto_exit_superscript: bool,
    pub auto_exit_subscript: bool,
    pub auto_exit_accent: bool,
    pub auto_exit_wrapper: bool,
    pub letter_shape: crate::styling::LetterShape,
    pub candidate_count: usize,
}

/// A row as the history keeps it.
#[derive(Debug, Clone, PartialEq)]
struct RowState {
    id: RowId,
    latex: String,
    anchor: usize,
    position: usize,
    mode: RowMode,
    display: DisplayStyle,
}

/// The rows as the history keeps them: every row with its selection, the active row, the selection across rows.
#[derive(Debug, Clone, PartialEq)]
pub struct DocState {
    rows: Vec<RowState>,
    active: usize,
    across: Option<Across>,
}

impl Step for DocState {
    fn text(&self) -> &str {
        &self.rows[self.active].latex
    }
    fn formula(&self) -> u64 {
        self.rows[self.active].id
    }
    fn same(&self, other: &Self) -> bool {
        self.rows.len() == other.rows.len()
            && self
                .rows
                .iter()
                .zip(&other.rows)
                .all(|(a, b)| a.latex == b.latex && a.mode == b.mode && a.display == b.display)
    }
}

/// A press held down: where it was, and whether the pointer has reached another row (the rows select from then on).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Press {
    anchor: Point,
    across: bool,
    last: Option<Point>,
}

pub struct Rows {
    pub rows: Vec<Row>,
    /// the row holding the caret (or the focus of a selection across rows)
    pub active: usize,
    pub(crate) across: Option<Across>,
    pub settings: RowSettings,
    /// the user's history the candidates follow, shared by the rows
    pub personal: crate::completion::Personal,
    /// the style chosen for what is typed next: it goes with the caret from row to row
    typing_style: Option<crate::styling::TypingStyle>,
    pub metrics: Metrics,
    /// how rows are written as LaTeX source for the user
    pub profile: crate::source::format::Profile,
    /// the user writes ≌ and ∽ in exam-zh's spelling (the setting)
    pub exam_zh: bool,
    history: History<DocState>,
    started: std::time::Instant,
    next_id: RowId,
    pub(crate) press: Option<Press>,
    /// a selection being dragged
    pub(crate) drag: Option<drag::Drag>,
    /// edits are being made into one step of the history (the formula edits are not recorded one by one)
    batch: bool,
    /// the rows' own state while they show a source draft's preview
    preview: Option<DocState>,
}

impl Rows {
    /// One row holding `latex`, the caret at its end; the formulas' size follows the zoom.
    pub fn new(latex: &str, mut options: EngineSvgOptions) -> Result<Rows, String> {
        let metrics = Metrics::default();
        options.font_size_px = metrics.font_px();
        let settings = RowSettings {
            options,
            judgment: Default::default(),
            align_rows: false,
            auto_exit_superscript: true,
            auto_exit_subscript: true,
            auto_exit_accent: true,
            auto_exit_wrapper: true,
            letter_shape: Default::default(),
            candidate_count: 6,
        };
        let mut rows = Rows {
            rows: Vec::new(),
            active: 0,
            across: None,
            settings,
            personal: Default::default(),
            typing_style: None,
            metrics,
            profile: Default::default(),
            exam_zh: true,
            history: History::default(),
            started: std::time::Instant::now(),
            next_id: 1,
            press: None,
            drag: None,
            batch: false,
            preview: None,
        };
        let editor = rows.new_editor(latex)?;
        let id = rows.new_id();
        rows.rows.push(Row {
            id,
            editor,
            mode: RowMode::Display,
            display: DisplayStyle::Default,
        });
        Ok(rows)
    }

    fn new_id(&mut self) -> RowId {
        self.next_id += 1;
        self.next_id - 1
    }

    /// An editor for a row, set as every row is.
    pub(crate) fn new_editor(&self, latex: &str) -> Result<Editor, String> {
        let mut e = Editor::from_latex(latex, self.settings.options.clone())?;
        configure(&self.settings, &mut e);
        Ok(e)
    }

    /// The settings changed: every row takes them and is laid out again.
    pub fn apply_settings(&mut self) {
        for row in &mut self.rows {
            configure(&self.settings, &mut row.editor);
            row.editor.relayout();
        }
    }

    /// A new row like the row at `like` (its mode and display style), holding `latex`.
    pub(crate) fn row_like(&mut self, like: usize, latex: &str) -> Result<Row, String> {
        let editor = self.new_editor(latex)?;
        let (mode, display) = (self.rows[like].mode, self.rows[like].display);
        Ok(Row {
            id: self.new_id(),
            editor,
            mode,
            display,
        })
    }

    pub fn active_editor(&self) -> &Editor {
        &self.rows[self.active].editor
    }

    /// Whether a selection across rows is made.
    pub fn across(&self) -> Option<Across> {
        self.across
    }

    /// Every row's LaTeX as one formula (latexOf): a single row as it is, several in `aligned` (each row's own
    /// alignment point first), unless they already make one environment together.
    pub fn latex(&self) -> String {
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|r| r.editor.model.latex().trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        let joined = rows.join("\n");
        if rows.len() <= 1 || crate::rows::structure::single_environment(&joined) {
            return joined;
        }
        let body: Vec<String> = rows.iter().map(|r| format!("&{r}")).collect();
        format!("\\begin{{aligned}}{}\\end{{aligned}}", body.join("\\\\"))
    }

    /// The rows now, as the history keeps them.
    pub(crate) fn state(&self) -> DocState {
        DocState {
            rows: self
                .rows
                .iter()
                .map(|r| RowState {
                    id: r.id,
                    latex: r.editor.model.latex(),
                    anchor: r.editor.model.anchor(),
                    position: r.editor.model.position(),
                    mode: r.mode,
                    display: r.display,
                })
                .collect(),
            active: self.active,
            across: self.across,
        }
    }

    fn now(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// Something done in the active row's formula: the row's edits go into the rows' history (`record`), or are left
    /// for the caller to make one step of (`None`).
    pub(crate) fn in_active<R>(&mut self, record: bool, f: impl FnOnce(&mut Editor) -> R) -> R {
        let i = self.active;
        let e = &mut self.rows[i].editor;
        std::mem::swap(&mut e.personal, &mut self.personal);
        e.typing_style = self.typing_style.take();
        let result = f(e);
        std::mem::swap(&mut e.personal, &mut self.personal);
        self.typing_style = e.typing_style.clone();
        let edits = std::mem::take(e.outbox.as_mut().expect("a row's editor has an outbox"));
        if record && !self.batch {
            for (before, after, kind) in edits {
                self.record(before, after, kind);
            }
        }
        result
    }

    /// An edit of the active row's formula from `before` to `after`, as the history records formula edits.
    fn record(&mut self, before: Snapshot, after: Snapshot, kind: EditKind) {
        let mut b = self.state();
        let mut a = b.clone();
        let i = self.active;
        b.rows[i].latex = before.latex;
        b.rows[i].anchor = before.anchor;
        b.rows[i].position = before.position;
        a.rows[i].latex = after.latex;
        a.rows[i].anchor = after.anchor;
        a.rows[i].position = after.position;
        let now = self.now();
        self.history.record(b, a, kind, false, now);
    }

    /// A change of the rows since `before`: one step of the history.
    pub(crate) fn push(&mut self, before: DocState) {
        if self.batch {
            return;
        }
        let after = self.state();
        if after.rows != before.rows {
            self.history.push(before, after);
        }
    }

    /// Back to the rows before the last step; false when there is none.
    pub fn undo(&mut self) -> bool {
        match self.history.undo() {
            Some(state) => {
                self.restore(&state);
                true
            }
            None => false,
        }
    }

    /// Forward again; false when nothing is undone.
    pub fn redo(&mut self) -> bool {
        match self.history.redo() {
            Some(state) => {
                self.restore(&state);
                true
            }
            None => false,
        }
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// The rows as a state of the history: rows kept by id (a formula that changed is set again), the others made.
    /// The active row takes the state's selection; another row the history did not change keeps its own.
    fn restore(&mut self, state: &DocState) {
        let mut old: Vec<Row> = std::mem::take(&mut self.rows);
        let mut kept = Vec::new();
        for (i, s) in state.rows.iter().enumerate() {
            let row = match old.iter().position(|r| r.id == s.id) {
                Some(at) => {
                    let mut row = old.swap_remove(at);
                    if row.editor.model.latex() != s.latex {
                        row.editor.set_value(&s.latex);
                    } else if i != state.active {
                        kept.push(i);
                    }
                    row
                }
                None => Row {
                    id: s.id,
                    editor: self
                        .new_editor(&s.latex)
                        .expect("the history's LaTeX parses"),
                    mode: s.mode,
                    display: s.display,
                },
            };
            self.rows.push(row);
        }
        for (i, (row, s)) in self.rows.iter_mut().zip(&state.rows).enumerate() {
            row.mode = s.mode;
            row.display = s.display;
            if kept.contains(&i) {
                continue;
            }
            let m = &mut row.editor.model;
            let last = m.last_offset();
            m.set_selection(s.anchor.min(last), s.position.min(last));
            m.mode = crate::text::caret_mode(m, m.position());
        }
        self.active = state.active.min(self.rows.len() - 1);
        self.across = state.across;
        self.press = None;
        self.drag = None;
    }

    /// The caret goes to another row: what the row it leaves was doing ends there (a command being typed is taken as
    /// typed, a Ctrl+G prefix is dropped).
    pub(crate) fn activate(&mut self, row: usize) {
        if row == self.active {
            return;
        }
        self.in_active(true, |e| {
            e.greek_prefix = false;
            if e.model.mode == crate::model::Mode::Latex {
                e.complete(crate::editor::Completion::Accept);
                e.relayout();
            }
        });
        self.history.commit();
        self.active = row;
    }

    /// The caret at `offset` of the active row's formula (snapped to a stop it may stand at); a command being typed
    /// that the caret leaves is taken as typed.
    pub(crate) fn caret_at(&mut self, offset: usize) {
        self.in_active(true, |e| {
            let before = e.snapshot();
            let offset = offset.min(e.model.last_offset());
            crate::navigation::go_to_stop(&mut e.model, offset);
            e.selection_changed();
            e.relayout();
            e.record(before, EditKind::Replace);
        });
    }
}

/// A row's editor set as the rows' settings say.
fn configure(s: &RowSettings, e: &mut Editor) {
    e.options = s.options.clone();
    e.judgment = s.judgment;
    e.align_rows = s.align_rows;
    e.auto_exit_superscript = s.auto_exit_superscript;
    e.auto_exit_subscript = s.auto_exit_subscript;
    e.auto_exit_accent = s.auto_exit_accent;
    e.auto_exit_wrapper = s.auto_exit_wrapper;
    e.letter_shape = s.letter_shape;
    e.candidate_count = s.candidate_count;
    e.outbox.get_or_insert_with(Vec::new);
}
