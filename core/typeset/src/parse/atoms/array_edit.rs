//! Editing an array's rows, columns and cells (ui/kernel/src/kernel/atoms/array.ts: setCell, addRowAfter,
//! addColumnAfter, removeRow; the provisional rows of an aligned typed without an alignment point).

use super::array::{array_data, cell_wrapper_span, new_first, wrappers_of, ArrayData};
use crate::parse::atom::{AtomId, AtomKind, Tree};
use crate::parse::types::{AtomType, Branch, ColumnFormat, GapValue, ParseMode};

fn array_data_mut(tree: &mut Tree, id: AtomId) -> &mut ArrayData {
    match &mut tree.atom_mut(id).kind {
        AtomKind::Array(a) => a,
        _ => panic!("an array"),
    }
}

/// An empty cell: its `first` atom, and a placeholder when asked (makeEmptyCell).
fn empty_cell(tree: &mut Tree, id: AtomId, placeholder: bool, mode: ParseMode) -> Vec<AtomId> {
    let first = new_first(tree, mode);
    tree.atom_mut(first).parent = Some(id);
    let mut cell = vec![first];
    if placeholder {
        let p = super::placeholder::new_placeholder(tree, None, None);
        tree.atom_mut(p).parent = Some(id);
        cell.push(p);
    }
    cell
}

/// Every cell's atoms know their cell (adjustBranches).
fn adjust_branches(tree: &mut Tree, id: AtomId) {
    let rows = array_data(tree, id).expect("an array").rows.clone();
    for (r, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            for &atom in cell.iter().flatten() {
                let a = tree.atom_mut(atom);
                a.parent = Some(id);
                a.parent_branch = Some(Branch::Cell(r, c));
            }
        }
    }
    tree.set_dirty(id);
}

/// A provisional row number follows the rows added or removed before it.
fn shift_provisional_rows(a: &mut ArrayData, from: usize, added: bool) {
    a.provisional_align_rows = a
        .provisional_align_rows
        .iter()
        .filter_map(|&r| match (r < from, added) {
            (true, _) => Some(r),
            (false, true) => Some(r + 1),
            (false, false) => (r > from).then(|| r - 1),
        })
        .collect();
}

/// Columns a span covers hold no cell; a column it no longer covers gets an empty cell (fixSpans).
fn fix_spans(tree: &mut Tree, id: AtomId) {
    let mode = tree.atom(id).mode;
    let rows = array_data(tree, id).expect("an array").rows.clone();
    let mut fixed = rows.clone();
    for (r, row) in rows.iter().enumerate() {
        let mut covered = 0usize;
        for (c, cell) in row.iter().enumerate() {
            let empty = cell
                .as_ref()
                .is_none_or(|cell| cell.iter().all(|&x| tree.is(x, AtomType::First)));
            if covered > 0 && empty {
                fixed[r][c] = None;
                covered -= 1;
                continue;
            }
            covered = 0;
            match cell {
                None => fixed[r][c] = Some(empty_cell(tree, id, false, mode)),
                Some(cell) => {
                    covered = cell_wrapper_span(wrappers_of(tree, Some(cell))).saturating_sub(1)
                }
            }
        }
    }
    array_data_mut(tree, id).rows = fixed;
}

/// Replace a cell's content; the cell keeps its `first` atom's wrappers (setCell).
pub fn set_cell(tree: &mut Tree, id: AtomId, row: usize, col: usize, atoms: &[AtomId]) {
    let mode = tree.atom(id).mode;
    let a = array_data(tree, id).expect("an array");
    let column_mode = a.column_mode(col, mode);
    let old = a.cell(row, col).expect("a cell").clone();
    for &atom in &old {
        let at = tree.atom_mut(atom);
        at.parent = None;
        at.parent_branch = None;
    }
    let first = new_first(tree, column_mode);
    if let Some(w) = tree.cell_wrappers.remove(&old[0]) {
        tree.cell_wrappers.insert(first, w);
    }
    let cell: Vec<AtomId> = std::iter::once(first)
        .chain(
            atoms
                .iter()
                .copied()
                .filter(|&x| !tree.is(x, AtomType::First)),
        )
        .collect();
    array_data_mut(tree, id).rows[row][col] = Some(cell);
    adjust_branches(tree, id);
}

/// A row of empty cells after `row` (addRowAfter): with placeholders unless the rows are display lines.
pub fn add_row_after(tree: &mut Tree, id: AtomId, row: usize) {
    let mode = tree.atom(id).mode;
    let a = array_data(tree, id).expect("an array");
    let (count, multiline) = (a.col_count(), a.is_multiline());
    let modes: Vec<ParseMode> = (0..count).map(|c| a.column_mode(c, mode)).collect();
    let cells: Vec<Option<Vec<AtomId>>> = modes
        .into_iter()
        .map(|m| Some(empty_cell(tree, id, !multiline, m)))
        .collect();
    let a = array_data_mut(tree, id);
    a.rows.insert(row + 1, cells);
    a.row_rules.insert(row + 1, Vec::new());
    shift_provisional_rows(a, row + 1, true);
    adjust_branches(tree, id);
}

/// A column of empty cells after `col` (addColumnAfter).
pub fn add_column_after(tree: &mut Tree, id: AtomId, col: usize) {
    let mode = tree.atom(id).mode;
    let count = array_data(tree, id).expect("an array").row_count();
    for r in 0..count {
        let cell = empty_cell(tree, id, false, mode);
        array_data_mut(tree, id).rows[r].insert(col + 1, Some(cell));
    }
    fix_spans(tree, id);
    adjust_branches(tree, id);
}

/// Remove a row; its atoms leave the tree (removeRow).
pub fn remove_row(tree: &mut Tree, id: AtomId, row: usize) {
    let a = array_data_mut(tree, id);
    let deleted = a.rows.remove(row);
    a.row_rules.remove(row);
    shift_provisional_rows(a, row, false);
    for &atom in deleted.iter().flatten().flatten() {
        let at = tree.atom_mut(atom);
        at.parent = None;
        at.parent_branch = None;
    }
    adjust_branches(tree, id);
}

/// Mark a row of an aligned as provisional, or take the mark away.
pub fn set_provisional_row(tree: &mut Tree, id: AtomId, row: usize, provisional: bool) {
    let rows = &mut array_data_mut(tree, id).provisional_align_rows;
    rows.retain(|&r| r != row);
    if provisional {
        rows.push(row);
    }
}

/// Columns for an aligned until it holds `required` (kernelEnsureAlignedColumnCapacity): pairs of a right- and a
/// left-aligned column.
pub fn ensure_aligned_column_capacity(tree: &mut Tree, id: AtomId, required: usize) {
    while array_data(tree, id).expect("an array").max_columns() < required {
        let a = array_data_mut(tree, id);
        let trailing_gap = matches!(a.col_format.last(), Some(ColumnFormat::Gap(_)));
        let trailing = if trailing_gap {
            a.col_format.pop()
        } else {
            None
        };
        a.col_format.extend([
            ColumnFormat::Gap(GapValue::Width(1.0)),
            ColumnFormat::Align("r".into()),
            ColumnFormat::Gap(GapValue::Width(0.25)),
            ColumnFormat::Align("l".into()),
            trailing.unwrap_or(ColumnFormat::Gap(GapValue::Width(0.0))),
        ]);
        tree.set_dirty(id);
    }
}
