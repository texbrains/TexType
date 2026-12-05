//! A formula's undo history (ui/editor/src/history/HistoryManager.ts, its formula edits): each edit keeps the
//! formula and selection before and after it; typing or deleting next to the previous edit within half a second is
//! the same step. A composition, a replacement or a paste is a step of its own.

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

#[derive(Debug, Clone)]
struct Entry {
    before: Snapshot,
    after: Snapshot,
}

#[derive(Debug, Clone)]
struct Pending {
    before: Snapshot,
    after: Snapshot,
    kind: EditKind,
    paste: bool,
    updated: u64,
}

const GROUP_MS: u64 = 500;
const MAX_ENTRIES: usize = 300;
const TRIM: usize = 50;

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    pending: Option<Pending>,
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

impl History {
    /// An edit (`now`: ms on any steady clock).
    pub fn record(
        &mut self,
        before: Snapshot,
        after: Snapshot,
        kind: EditKind,
        paste: bool,
        now: u64,
    ) {
        if before.latex == after.latex {
            return;
        }
        self.redo.clear();
        let kind = normalize(kind, &before.latex, &after.latex);
        let merge = self.pending.as_ref().is_some_and(|p| {
            // the next edit continues where the pending one ended (formulaEditsAreAdjacent)
            let (p_start, _, p_after_end) = difference(&p.before.latex, &p.after.latex);
            let (n_start, n_before_end, _) = difference(&before.latex, &after.latex);
            let adjacent = match p.kind {
                EditKind::Insert => n_start == p_after_end,
                EditKind::DeleteBackward => n_before_end == p_start,
                EditKind::DeleteForward => n_start == p_start,
                _ => false,
            };
            matches!(
                p.kind,
                EditKind::Insert | EditKind::DeleteBackward | EditKind::DeleteForward
            ) && p.kind == kind
                && p.paste == paste
                && now.saturating_sub(p.updated) <= GROUP_MS
                && p.after.latex == before.latex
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
                updated: now,
            });
        }
        if matches!(kind, EditKind::Composition | EditKind::Replace) || paste {
            self.commit();
        }
    }

    fn commit(&mut self) {
        let Some(p) = self.pending.take() else { return };
        if p.before.latex == p.after.latex {
            return;
        }
        self.undo.push(Entry {
            before: p.before,
            after: p.after,
        });
        self.redo.clear();
        if self.undo.len() > MAX_ENTRIES {
            self.undo.drain(..TRIM);
        }
    }

    /// The state to go back to, if any.
    pub fn undo(&mut self) -> Option<Snapshot> {
        self.commit();
        let entry = self.undo.pop()?;
        let before = entry.before.clone();
        self.redo.push(entry);
        Some(before)
    }

    /// The state to go forward to, if any.
    pub fn redo(&mut self) -> Option<Snapshot> {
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
}
