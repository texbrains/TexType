//! The undo history (ui/editor/src/history/HistoryManager.ts): each step keeps the state before and after it. A
//! formula edit (`record`): typing or deleting next to the previous edit in the same formula within half a second is
//! the same step; a composition, a replacement or a paste is a step of its own. A change of the rows (`push`) is
//! always a step of its own. The LaTeX source applied as it is typed (`record_source`): applies less than 900 ms
//! apart are one step, gone when they come back to where it began.

/// What an edit did (inferEditKind, then normalized by the text that changed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    Insert,
    DeleteBackward,
    DeleteForward,
    Composition,
    Replace,
}

/// The formula and its selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub latex: String,
    pub anchor: usize,
    pub position: usize,
}

/// A state the history keeps: the text of the formula an edit changes, and which formula that is (edits of different
/// formulas are never one step).
pub trait Step: Clone {
    fn text(&self) -> &str;
    fn formula(&self) -> u64 {
        0
    }
    /// Whether two states hold the same formulas (selections aside).
    fn same(&self, other: &Self) -> bool {
        self.text() == other.text()
    }
}

impl Step for Snapshot {
    fn text(&self) -> &str {
        &self.latex
    }
}

#[derive(Debug, Clone)]
struct Entry<S> {
    before: S,
    after: S,
}

#[derive(Debug, Clone)]
struct Pending<S> {
    before: S,
    after: S,
    kind: EditKind,
    paste: bool,
    /// the source applied as it is typed
    source: bool,
    updated: u64,
}

const GROUP_MS: u64 = 500;
const SOURCE_GROUP_MS: u64 = 900;
const MAX_ENTRIES: usize = 300;
const TRIM: usize = 50;

#[derive(Debug)]
pub struct History<S = Snapshot> {
    undo: Vec<Entry<S>>,
    redo: Vec<Entry<S>>,
    pending: Option<Pending<S>>,
}

impl<S> Default for History<S> {
    fn default() -> Self {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
            pending: None,
        }
    }
}

/// Where two texts differ: the shared start, and the ends of the changed parts (textDifference).
fn difference(before: &str, after: &str) -> (usize, usize, usize) {
    let (b, a): (Vec<char>, Vec<char>) = (before.chars().collect(), after.chars().collect());
    let mut start = 0;
    while start < b.len().min(a.len()) && b[start] == a[start] {
        start += 1;
    }
    let (mut before_end, mut after_end) = (b.len(), a.len());
    while before_end > start && after_end > start && b[before_end - 1] == a[after_end - 1] {
        before_end -= 1;
        after_end -= 1;
    }
    (start, before_end, after_end)
}

/// The kind the changed text shows (normalizeFormulaEditKind).
fn normalize(kind: EditKind, before: &str, after: &str) -> EditKind {
    if kind == EditKind::Composition {
        return kind;
    }
    let (start, before_end, after_end) = difference(before, after);
    match (before_end - start, after_end - start) {
        (0, inserted) if inserted > 0 => EditKind::Insert,
        (removed, 0) if removed > 0 => {
            if kind == EditKind::DeleteForward {
                EditKind::DeleteForward
            } else {
                EditKind::DeleteBackward
            }
        }
        _ => EditKind::Replace,
    }
}

impl<S: Step> History<S> {
    /// A formula edit (`now`: ms on any steady clock).
    pub fn record(&mut self, before: S, after: S, kind: EditKind, paste: bool, now: u64) {
        if before.text() == after.text() {
            return;
        }
        self.redo.clear();
        let kind = normalize(kind, before.text(), after.text());
        let merge = self.pending.as_ref().is_some_and(|p| {
            // the next edit continues where the pending one ended (formulaEditsAreAdjacent)
            let (p_start, _, p_after_end) = difference(p.before.text(), p.after.text());
            let (n_start, n_before_end, _) = difference(before.text(), after.text());
            let adjacent = match p.kind {
                EditKind::Insert => n_start == p_after_end,
                EditKind::DeleteBackward => n_before_end == p_start,
                EditKind::DeleteForward => n_start == p_start,
                _ => false,
            };
            matches!(
                p.kind,
                EditKind::Insert | EditKind::DeleteBackward | EditKind::DeleteForward
            ) && !p.source
                && p.kind == kind
                && p.paste == paste
                && now.saturating_sub(p.updated) <= GROUP_MS
                && p.after.formula() == before.formula()
                && p.after.text() == before.text()
                && adjacent
        });
        if merge {
            let p = self.pending.as_mut().expect("checked");
            p.after = after;
            p.updated = now;
        } else {
            self.commit();
            self.pending = Some(Pending {
                before,
                after,
                kind,
                paste,
                source: false,
                updated: now,
            });
        }
        if matches!(kind, EditKind::Composition | EditKind::Replace) || paste {
            self.commit();
        }
    }

    /// The source applied (`now` as for `record`).
    pub fn record_source(&mut self, before: S, after: S, now: u64) {
        self.redo.clear();
        if let Some(p) = self.pending.as_mut().filter(|p| {
            p.source && now.saturating_sub(p.updated) <= SOURCE_GROUP_MS && p.after.same(&before)
        }) {
            if p.before.same(&after) {
                self.pending = None;
            } else {
                p.after = after;
                p.updated = now;
            }
            return;
        }
        self.commit();
        self.pending = Some(Pending {
            before,
            after,
            kind: EditKind::Replace,
            paste: false,
            source: true,
            updated: now,
        });
    }

    /// A change of the rows: a step of its own.
    pub fn push(&mut self, before: S, after: S) {
        self.commit();
        self.entry(before, after);
    }

    /// The pending edit becomes a step: the next edit starts another.
    pub fn commit(&mut self) {
        let Some(p) = self.pending.take() else { return };
        if p.before.same(&p.after) {
            return;
        }
        self.entry(p.before, p.after);
    }

    fn entry(&mut self, before: S, after: S) {
        self.undo.push(Entry { before, after });
        self.redo.clear();
        if self.undo.len() > MAX_ENTRIES {
            self.undo.drain(..TRIM);
        }
    }

    /// The state to go back to, if any.
    pub fn undo(&mut self) -> Option<S> {
        self.commit();
        let entry = self.undo.pop()?;
        let before = entry.before.clone();
        self.redo.push(entry);
        Some(before)
    }

    /// The state to go forward to, if any.
    pub fn redo(&mut self) -> Option<S> {
        self.commit();
        let entry = self.redo.pop()?;
        let after = entry.after.clone();
        self.undo.push(entry);
        Some(after)
    }

    pub fn can_undo(&self) -> bool {
        self.pending.is_some() || !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(latex: &str, at: usize) -> Snapshot {
        Snapshot {
            latex: latex.into(),
            anchor: at,
            position: at,
        }
    }

    #[test]
    fn typing_in_a_row_is_one_step_and_a_pause_starts_another() {
        let mut h = History::default();
        h.record(s("", 0), s("a", 1), EditKind::Insert, false, 0);
        h.record(s("a", 1), s("ab", 2), EditKind::Insert, false, 300);
        h.record(s("ab", 2), s("abc", 3), EditKind::Insert, false, 1000);
        assert_eq!(h.undo(), Some(s("ab", 2)));
        assert_eq!(h.undo(), Some(s("", 0)));
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo(), Some(s("ab", 2)));
    }

    #[test]
    fn a_deletion_after_typing_is_a_step_of_its_own() {
        let mut h = History::default();
        h.record(s("", 0), s("ab", 2), EditKind::Insert, false, 0);
        h.record(s("ab", 2), s("a", 1), EditKind::DeleteBackward, false, 100);
        assert_eq!(h.undo(), Some(s("ab", 2)));
        assert_eq!(h.undo(), Some(s("", 0)));
    }

    #[test]
    fn a_replacement_is_never_merged() {
        let mut h = History::default();
        h.record(s("sin", 3), s("\\sin", 1), EditKind::Insert, false, 0);
        h.record(s("\\sin", 1), s("\\sin x", 2), EditKind::Insert, false, 100);
        assert_eq!(h.undo(), Some(s("\\sin", 1)));
        assert_eq!(h.undo(), Some(s("sin", 3)));
    }

    #[test]
    fn source_applies_close_together_are_one_step_gone_when_they_come_back() {
        let mut h = History::default();
        h.record_source(s("a", 1), s("ab", 2), 0);
        h.record_source(s("ab", 2), s("abc", 3), 800);
        h.record_source(s("abc", 3), s("abcd", 4), 2000);
        assert_eq!(h.undo(), Some(s("abc", 3)));
        assert_eq!(h.undo(), Some(s("a", 1)));
        let mut back = History::default();
        back.record_source(s("a", 1), s("ab", 2), 0);
        back.record_source(s("ab", 2), s("a", 1), 100);
        assert!(!back.can_undo());
    }
}
