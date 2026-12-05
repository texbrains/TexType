//! Restore after a rewrite (ui/kernel/EDITING.md §6.10). When the formula is replaced (an input conversion, a reparse),
//! the caret is carried through an alignment of the old and new atoms: if the atom before the caret survived, the caret
//! follows it; if it was rewritten, the caret goes after its replacement.

use crate::model::Model;
use crate::navigation::{go_to, go_to_stop, Outcome};
use crate::stops::allowed_stops;
use typeset::parse::{AtomId, Branch};

/// The caret and the formula it was in, to carry through a rewrite.
#[derive(Debug, Clone, PartialEq)]
pub struct CaretSnapshot {
    pub atoms: Vec<String>,
    pub position: usize,
    pub anchor: usize,
    pub collapsed: bool,
}

/// An atom as the alignment compares it: what it is and where in the structure.
fn describe(model: &Model, atom: AtomId) -> String {
    let tree = &model.tree;
    let at = tree.atom(atom);
    let mut depth = 0;
    let mut p = at.parent;
    while let Some(x) = p {
        depth += 1;
        p = tree.atom(x).parent;
    }
    let branch = match at.parent_branch {
        Some(Branch::Named(n)) => format!("{n:?}").to_lowercase(),
        Some(Branch::Cell(r, c)) => format!("{r},{c}"),
        None => String::new(),
    };
    format!(
        "{}|{}|{}|{branch}|{depth}",
        at.type_.map_or("", |t| t.as_str()),
        at.value.as_deref().unwrap_or(""),
        at.command
    )
}

fn describe_all(model: &Model) -> Vec<String> {
    (0..=model.last_offset())
        .filter_map(|o| model.at(o))
        .map(|a| describe(model, a))
        .collect()
}

pub fn capture_caret(model: &Model) -> CaretSnapshot {
    CaretSnapshot {
        atoms: describe_all(model),
        position: model.position(),
        anchor: model.anchor(),
        collapsed: model.selection_is_collapsed(),
    }
}

/// For each old offset, the new offset of the same atom (None: rewritten), by a longest common subsequence.
fn align(a: &[String], b: &[String]) -> Vec<Option<usize>> {
    let (n, m) = (a.len(), b.len());
    // suffix LCS lengths: lcs[i][j] for a[i..], b[j..]
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let mut map = vec![None; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            map[i] = Some(j);
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    map
}

/// Where an old offset is in the new formula.
fn carry(map: &[Option<usize>], offset: usize, new_last: usize) -> usize {
    if let Some(Some(o)) = map.get(offset) {
        return *o;
    }
    // rewritten: after the replacement, i.e. just before the next atom that survived
    map.iter()
        .skip(offset + 1)
        .flatten()
        .next()
        .map_or(new_last, |o| o.saturating_sub(1))
}

/// Put the caret (a selection collapses to its moving end) where the snapshot's caret went.
pub fn restore_caret(model: &mut Model, snapshot: &CaretSnapshot) -> Outcome {
    let map = align(&snapshot.atoms, &describe_all(model));
    let target = carry(&map, snapshot.position, model.last_offset()).min(model.last_offset());
    let stops = allowed_stops(model);
    if !stops.contains(&target) {
        // the nearest stop at or after it (else before it)
        let t = stops
            .iter()
            .copied()
            .find(|&s| s >= target)
            .or(stops.last().copied())
            .unwrap_or(0);
        return go_to(model, t, 0);
    }
    go_to_stop(model, target)
}
