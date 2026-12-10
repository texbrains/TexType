//! Rows and columns while typing (ui/kernel/src/kernel/editor-model/array.ts, commands-move.ts; Enter and & from
//! ui/kernel/src/keys.ts): a new row (Tab in the last cell, Enter in cases), the next column (&), an alignment point
//! (& in aligned), a line break inside the formula (Shift+Enter).

use crate::model::Model;
use crate::navigation::{enter_slot, go_to_stop, Direction};
use crate::structures::Slot;
use typeset::parse::atoms::array::array_data;
use typeset::parse::atoms::array_edit::{
    add_column_after, add_row_after as array_add_row_after, ensure_aligned_column_capacity,
    set_cell, set_provisional_row,
};
use typeset::parse::kinds::environments::make as make_environment;
use typeset::parse::{AtomId, AtomKind, AtomType, Branch};

/// What Enter does (keys.ts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterAction {
    /// Shift+Enter: a line break inside the formula (it becomes aligned or gathered)
    RowBreak,
    /// in the LaTeX box: the typed command is completed
    Complete,
    /// inside cases: a new case row
    CaseRow,
    /// elsewhere: the host splits the formula's row at the caret
    SplitRow,
}

/// What & does (keys.ts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmpersandAction {
    /// in aligned/align: an alignment point
    AlignmentPoint,
    /// at the top level of a row whose rows are written as align: the host inserts the row's alignment marker
    AlignmentMarker,
    /// in a matrix, cases or array: the cell on the right, or a new column at the end of the row
    NextColumn,
    /// elsewhere: the character
    Character,
}

/// Environments of column pairs (aligned, amsmath's align, flalign, alignat): & is an alignment point.
pub fn is_align_environment(name: &str) -> bool {
    matches!(
        name,
        "aligned"
            | "alignedat"
            | "align"
            | "align*"
            | "flalign"
            | "flalign*"
            | "alignat"
            | "alignat*"
    )
}

fn environment_name(model: &Model, array: AtomId) -> String {
    array_data(&model.tree, array)
        .expect("an array")
        .environment_name
        .clone()
}

/// The environment of the array holding the caret, if any.
fn environment_at(model: &Model) -> Option<String> {
    let mut a = model
        .at(model.position())
        .and_then(|x| model.tree.atom(x).parent);
    while let Some(x) = a {
        if model.tree.is(x, AtomType::Array) {
            return Some(environment_name(model, x));
        }
        a = model.tree.atom(x).parent;
    }
    None
}

/// Enter (`shift`: with Shift alone; `raw_latex`: the LaTeX box holds typed text).
pub fn enter_action(model: &Model, shift: bool, plain: bool, raw_latex: bool) -> EnterAction {
    if shift && plain && !raw_latex {
        return EnterAction::RowBreak;
    }
    if raw_latex || model.mode() == crate::model::Mode::Latex {
        return EnterAction::Complete;
    }
    if environment_at(model).as_deref() == Some("cases") {
        return EnterAction::CaseRow;
    }
    EnterAction::SplitRow
}

/// How deep the caret's atom is (0: in the formula's top level).
fn caret_depth(model: &Model) -> usize {
    let atom = model
        .at(model.position())
        .or_else(|| model.at(model.position().saturating_sub(1)));
    let mut depth: isize = -1;
    let mut a = atom.and_then(|x| model.tree.atom(x).parent);
    while let Some(x) = a {
        depth += 1;
        a = model.tree.atom(x).parent;
    }
    depth.max(0) as usize
}

/// & (`plain`: no Ctrl, Alt or Meta; `align_rows`: multi-line formulas are written as align).
pub fn ampersand_action(
    model: &Model,
    plain: bool,
    raw_latex: bool,
    align_rows: bool,
) -> AmpersandAction {
    if !plain || raw_latex {
        return AmpersandAction::Character;
    }
    let environment = environment_at(model);
    if environment.as_deref().is_some_and(is_align_environment) {
        return AmpersandAction::AlignmentPoint;
    }
    if align_rows && environment.is_none() && caret_depth(model) == 0 {
        return AmpersandAction::AlignmentMarker;
    }
    if environment.is_some() {
        AmpersandAction::NextColumn
    } else {
        AmpersandAction::Character
    }
}

fn cell_of(model: &Model, atom: AtomId) -> Option<(AtomId, usize, usize)> {
    let a = model.tree.atom(atom);
    match (a.parent, a.parent_branch) {
        (Some(p), Some(Branch::Cell(r, c))) if model.tree.is(p, AtomType::Array) => Some((p, r, c)),
        _ => None,
    }
}

fn cell(model: &Model, array: AtomId, row: usize, col: usize) -> Option<Vec<AtomId>> {
    array_data(&model.tree, array).and_then(|a| a.cell(row, col).cloned())
}

/// The array holding the caret (parentEnvironment).
fn parent_environment(model: &Model) -> Option<AtomId> {
    let mut parent = model
        .at(model.position())
        .and_then(|x| model.tree.atom(x).parent)?;
    while model.tree.atom(parent).parent.is_some() && !model.tree.is(parent, AtomType::Array) {
        parent = model.tree.atom(parent).parent.expect("checked");
    }
    model.tree.is(parent, AtomType::Array).then_some(parent)
}

fn is_placeholder_cell(model: &Model, array: AtomId, row: usize, col: usize) -> bool {
    cell(model, array, row, col)
        .is_some_and(|c| c.len() == 2 && model.tree.is(c[1], AtomType::Placeholder))
}

fn select_cell(model: &mut Model, array: AtomId, row: usize, col: usize) {
    model.refresh_offsets();
    if let Some(c) = cell(model, array, row, col) {
        let from = model.offset_of(c[0]).expect("an atom");
        let to = model.offset_of(*c.last().expect("atoms")).expect("an atom");
        model.set_selection(from, to);
    }
}

fn set_position_in_cell(model: &mut Model, array: AtomId, row: usize, col: usize, start: bool) {
    model.refresh_offsets();
    if let Some(c) = cell(model, array, row, col) {
        let atom = if start {
            c[0]
        } else {
            *c.last().expect("atoms")
        };
        let o = model.offset_of(atom).expect("an atom");
        go_to_stop(model, o);
    }
}

fn caret_at_first_of(model: &mut Model, array: AtomId, row: usize, col: usize) {
    model.refresh_offsets();
    let first = cell(model, array, row, col).expect("a cell")[0];
    let o = model.offset_of(first).expect("an atom");
    model.set_selection(o, o);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Where {
    AfterRow,
    AfterColumn,
}

fn placeholder_cell(model: &mut Model) -> Vec<AtomId> {
    vec![typeset::parse::atoms::placeholder::new_placeholder(
        &mut model.tree,
        None,
        None,
    )]
}

/// The array the caret is in, with its cell; else an array made from the context (parentArray): the root becomes
/// lines (rows) or split (columns), a \left...\right a matrix or cases around its content.
fn parent_array(model: &mut Model, at: Where) -> Option<(AtomId, usize, usize)> {
    let mut atom = model.at(model.position());
    while let Some(a) = atom.filter(|&a| {
        !model
            .tree
            .atom(a)
            .parent
            .is_some_and(|p| model.tree.is(p, AtomType::Array))
    }) {
        atom = model.tree.atom(a).parent;
    }
    if let Some(a) = atom {
        let at = model.tree.atom(a);
        if let (Some(p), Some(Branch::Cell(r, c))) = (at.parent, at.parent_branch) {
            return Some((p, r, c));
        }
        return None;
    }
    let cursor = model.at(model.position()).expect("an atom");
    let parent = model.tree.atom(cursor).parent.expect("in a slot");
    // 1/ at the top level of the root
    if model.tree.atom(parent).parent.is_none() {
        let position = model.position();
        let mut second = model.extract_atoms(position, model.last_offset());
        let mut first = model.extract_atoms(0, position);
        let array = if at == Where::AfterColumn {
            if first.is_empty() {
                first = placeholder_cell(model);
            }
            if second.is_empty() {
                second = placeholder_cell(model);
            }
            make_environment(&mut model.tree, "split", vec![vec![first, second]])
        } else {
            make_environment(&mut model.tree, "lines", vec![vec![first], vec![second]])
        };
        model.root = array;
        model.tree.root = array;
        model.refresh_offsets();
        if at == Where::AfterColumn {
            if is_placeholder_cell(model, array, 0, 0) {
                select_cell(model, array, 0, 0);
            } else if is_placeholder_cell(model, array, 0, 1) {
                select_cell(model, array, 0, 1);
            } else {
                let o = model.offset_of(cursor).expect("an atom");
                model.set_selection(o, o);
            }
        } else {
            select_cell(model, array, 1, 0);
        }
        return None;
    }
    // 2/ inside a \left...\right
    let AtomKind::LeftRight {
        left_delim,
        right_delim,
        ..
    } = model.tree.atom(parent).kind.clone()
    else {
        return None;
    };
    let body = model
        .tree
        .branch_atoms(parent, typeset::parse::BranchName::Body);
    let last = model
        .offset_of(*body.last().expect("atoms"))
        .expect("an atom");
    let first_offset = model.offset_of(body[0]).expect("an atom");
    let position = model.position();
    let mut second = model.extract_atoms(position, last);
    let mut first = model.extract_atoms(first_offset, position);
    if first.is_empty() {
        first = placeholder_cell(model);
    }
    if second.is_empty() {
        second = placeholder_cell(model);
    }
    let (l, r) = (left_delim.as_deref(), right_delim.as_deref());
    let name = match (l, r) {
        (Some("("), Some(")" | "?")) => "pmatrix",
        (Some("[" | "\\lbrack"), Some("]" | "\\rbrack" | "?")) => "bmatrix",
        (Some("\\vert"), Some("\\vert")) => "vmatrix",
        (Some("\\Vert"), Some("\\Vert")) => "Vmatrix",
        (Some("{" | "\\lbrace"), Some("." | "?")) => "cases",
        _ => "pmatrix",
    };
    let rows = if at == Where::AfterColumn {
        vec![vec![first, second]]
    } else {
        vec![vec![first], vec![second]]
    };
    let array = make_environment(&mut model.tree, name, rows);
    let grand = model.tree.atom(parent).parent.expect("in a slot");
    model.tree.add_child_before(grand, array, parent);
    model.tree.remove_child(grand, parent);
    model.refresh_offsets();
    let (r2, c2) = if at == Where::AfterColumn {
        (0, 1)
    } else {
        (1, 0)
    };
    if is_placeholder_cell(model, array, 0, 0) {
        select_cell(model, array, 0, 0);
    } else if is_placeholder_cell(model, array, r2, c2) {
        select_cell(model, array, r2, c2);
    } else if let Some(o) = model.offset_of(cursor) {
        model.set_selection(o, o);
    }
    None
}

/// Add a row or column at the caret's cell (addCell); false where the format has no room for a column.
fn add_cell(model: &mut Model, at: Where) -> bool {
    let Some((array, row, col)) = parent_array(model, at) else {
        return true;
    };
    match at {
        Where::AfterRow => {
            array_add_row_after(&mut model.tree, array, row);
            set_position_in_cell(model, array, row + 1, 0, false);
        }
        Where::AfterColumn => {
            let a = array_data(&model.tree, array).expect("an array");
            if a.max_columns() <= a.col_count() {
                return false;
            }
            add_column_after(&mut model.tree, array, col);
            set_position_in_cell(model, array, row, col + 1, false);
        }
    }
    true
}

/// A row after the caret's (addRowAfter): in display lines the row is split at the caret.
pub fn add_row_after(model: &mut Model) -> bool {
    let cursor = model.at(model.position()).expect("an atom");
    let at = model.tree.atom(cursor);
    if !matches!(at.parent_branch, Some(Branch::Cell(..)))
        && at.parent != Some(model.root)
        && !model.tree.is(model.root, AtomType::Root)
    {
        return false;
    }
    let multiline = parent_environment(model)
        .and_then(|a| array_data(&model.tree, a))
        .is_some_and(|a| a.is_multiline());
    if multiline {
        if !model.selection_is_collapsed() {
            let (lo, hi) = model.range();
            model.delete_atoms(lo, hi);
        }
        let mut atom = model.at(model.position()).expect("an atom");
        while !matches!(model.tree.atom(atom).parent_branch, Some(Branch::Cell(..))) {
            atom = model.tree.atom(atom).parent.expect("in a cell");
        }
        let (array, row, col) = cell_of(model, atom).expect("in a cell");
        let siblings = cell(model, array, row, col).expect("a cell");
        let last = model
            .offset_of(*siblings.last().expect("atoms"))
            .expect("an atom");
        let first = model.offset_of(siblings[0]).expect("an atom");
        let position = model.position();
        let after = model.extract_atoms(position, last);
        let before = model.extract_atoms(first, position);
        set_cell(&mut model.tree, array, row, col, &before);
        model.refresh_offsets();
        add_cell(model, Where::AfterRow);
        set_cell(&mut model.tree, array, row + 1, col, &after);
        caret_at_first_of(model, array, row + 1, col);
        return true;
    }
    add_cell(model, Where::AfterRow);
    true
}

/// Tab in the last cell adds a row (kernelTabAddRow): from the end of the caret's cell.
pub fn tab_add_row(model: &mut Model) -> bool {
    let mut child = model.at(model.position());
    while let Some(c) =
        child.filter(|&c| cell_of(model, c).is_none() && model.tree.atom(c).parent.is_some())
    {
        child = model.tree.atom(c).parent;
    }
    let Some((array, row, col)) = child.and_then(|c| cell_of(model, c)) else {
        return false;
    };
    if let Some(&last) = cell(model, array, row, col)
        .and_then(|c| c.last().copied())
        .as_ref()
    {
        let o = model.offset_of(last).expect("an atom");
        model.set_selection(o, o);
    }
    add_row_after(model)
}

/// & in a matrix, cases or array (kernelNextColumn): the cell on the right, at its first empty slot, else a new
/// column at the end of the row. False outside a cell, where & stays a character.
pub fn next_column(model: &mut Model) -> bool {
    let atom = model.at(model.range().1).expect("an atom");
    let Some((array, row, col)) = cell_of(model, atom) else {
        return false;
    };
    let a = array_data(&model.tree, array).expect("an array");
    if a.environment_name == "lines" {
        return false;
    }
    if col + 1 < a.col_count() && a.cell(row, col + 1).is_some() {
        enter_slot(
            model,
            Slot {
                owner: array,
                key: Branch::Cell(row, col + 1),
            },
            Direction::Forward,
        );
        return true;
    }
    if a.max_columns() <= a.col_count() {
        return false;
    }
    let last = *cell(model, array, row, col)
        .expect("a cell")
        .last()
        .expect("atoms");
    let o = model.offset_of(last).expect("an atom");
    model.set_selection(o, o);
    add_cell(model, Where::AfterColumn)
}

fn empty_aligned_cell(model: &Model, c: Option<&Vec<AtomId>>) -> bool {
    c.is_none_or(|c| c.iter().all(|&x| model.tree.is(x, AtomType::First)))
}

/// & in aligned/align (kernelInsertAlignmentPoint): what follows the caret goes to the next column. A provisional
/// row (typed in the second cell) is committed: what precedes the caret goes to the right-aligned first cell.
pub fn insert_alignment_point(model: &mut Model) -> bool {
    let Some(array) = parent_environment(model) else {
        return false;
    };
    if !is_align_environment(&environment_name(model, array)) {
        return false;
    }
    if !model.selection_is_collapsed() {
        let (lo, hi) = model.range();
        model.delete_atoms(lo, hi);
    }
    let cursor = model.at(model.position()).expect("an atom");
    let Some((parent, row, col)) = cell_of(model, cursor).filter(|(p, ..)| *p == array) else {
        return true;
    };
    let siblings = cell(model, parent, row, col).expect("a cell");
    let split = siblings
        .iter()
        .position(|&a| a == cursor)
        .expect("in the cell")
        + 1;
    let before: Vec<AtomId> = siblings[1..split].to_vec();
    let after: Vec<AtomId> = siblings[split..].to_vec();
    let a = array_data(&model.tree, array).expect("an array");
    if col == 1
        && empty_aligned_cell(model, a.cell(row, 0))
        && (a.provisional_align_rows.contains(&row)
            || (is_align_environment(&a.environment_name) && a.col_count() == 2))
    {
        set_cell(&mut model.tree, array, row, 0, &before);
        set_cell(&mut model.tree, array, row, 1, &after);
        set_provisional_row(&mut model.tree, array, row, false);
        caret_at_first_of(model, array, row, 1);
        return true;
    }
    let target = col + 1;
    let target_empty = a
        .cell(row, target)
        .is_some_and(|c| empty_aligned_cell(model, Some(c)));
    let col_count = a.col_count();
    set_cell(&mut model.tree, array, row, col, &before);
    if !target_empty {
        ensure_aligned_column_capacity(&mut model.tree, array, col_count + 1);
        add_column_after(&mut model.tree, array, col);
    }
    set_cell(&mut model.tree, array, row, target, &after);
    caret_at_first_of(model, array, row, target);
    true
}

/// The row's alignment marker (a top-level & typed before the first Shift+Enter): its command and class.
fn is_alignment_marker(model: &Model, atom: AtomId) -> bool {
    let a = model.tree.atom(atom);
    a.command == "\\class"
        && a.args
            .as_ref()
            .and_then(|args| args.first())
            .and_then(|x| x.as_ref())
            .and_then(|x| x.as_str())
            == Some("kernel-align-marker")
}

/// The atoms before and after the alignment marker, if there is one.
fn split_at_alignment_marker(
    model: &Model,
    atoms: &[AtomId],
) -> Option<(Vec<AtomId>, Vec<AtomId>)> {
    let index = atoms.iter().position(|&a| is_alignment_marker(model, a))?;
    Some((atoms[..index].to_vec(), atoms[index + 1..].to_vec()))
}

/// Shift+Enter (kernelInsertRowBreak): the caret's slot splits into rows; a cell adds a row to its array, any other
/// slot becomes an `environment` ("aligned" or "gathered") of two rows. A new aligned row starts provisional.
pub fn insert_row_break(model: &mut Model, environment: &str) -> bool {
    if environment != "aligned" && environment != "gathered" {
        return false;
    }
    if !model.selection_is_collapsed() {
        let (lo, hi) = model.range();
        model.delete_atoms(lo, hi);
    }
    let body: Vec<AtomId> = model
        .tree
        .branch(model.root, typeset::parse::BranchName::Body)
        .map(|b| {
            b.iter()
                .copied()
                .filter(|&a| !model.tree.is(a, AtomType::First))
                .collect()
        })
        .unwrap_or_default();
    // a caret outside a standalone array stands in its first or last cell
    if body.len() == 1
        && model.tree.is(body[0], AtomType::Array)
        && (model.position() == 0 || model.position() == model.last_offset())
    {
        let a = array_data(&model.tree, body[0]).expect("an array");
        let at_start = model.position() == 0;
        let (row, col) = if at_start {
            (0, 0)
        } else {
            (a.row_count() - 1, a.col_count() - 1)
        };
        set_position_in_cell(model, body[0], row, col, at_start);
    }
    let cursor = model.at(model.position()).expect("an atom");
    let (Some(parent), Some(branch)) = (
        model.tree.atom(cursor).parent,
        model.tree.atom(cursor).parent_branch,
    ) else {
        return true;
    };
    match branch {
        Branch::Cell(row, col) => {
            let siblings = cell(model, parent, row, col).expect("a cell");
            let split = siblings
                .iter()
                .position(|&a| a == cursor)
                .expect("in the cell")
                + 1;
            let before: Vec<AtomId> = siblings[1..split].to_vec();
            let after: Vec<AtomId> = siblings[split..].to_vec();
            set_cell(&mut model.tree, parent, row, col, &before);
            array_add_row_after(&mut model.tree, parent, row);
            let a = array_data(&model.tree, parent).expect("an array");
            if is_align_environment(&a.environment_name) {
                for column in 0..a.col_count() {
                    set_cell(&mut model.tree, parent, row + 1, column, &[]);
                }
                if let Some((a0, a1)) = split_at_alignment_marker(model, &after) {
                    set_cell(&mut model.tree, parent, row + 1, 0, &a0);
                    set_cell(&mut model.tree, parent, row + 1, 1, &a1);
                    caret_at_first_of(model, parent, row + 1, 0);
                } else {
                    // a new align row types into its left-aligned second cell until an & commits it
                    set_provisional_row(&mut model.tree, parent, row + 1, true);
                    set_cell(&mut model.tree, parent, row + 1, 1, &after);
                    caret_at_first_of(model, parent, row + 1, 1);
                }
            } else {
                set_cell(&mut model.tree, parent, row + 1, col, &after);
                caret_at_first_of(model, parent, row + 1, col);
            }
        }
        Branch::Named(name) => {
            let siblings = model.tree.branch_atoms(parent, name);
            let split = siblings
                .iter()
                .position(|&a| a == cursor)
                .expect("in the branch")
                + 1;
            let before: Vec<AtomId> = siblings[..split]
                .iter()
                .copied()
                .filter(|&a| !model.tree.is(a, AtomType::First))
                .collect();
            let after: Vec<AtomId> = siblings[split..].to_vec();
            model.tree.remove_branch(parent, name);
            let aligned = environment == "aligned";
            let before_cells = if aligned {
                split_at_alignment_marker(model, &before)
            } else {
                None
            };
            let after_cells = if aligned {
                split_at_alignment_marker(model, &after)
            } else {
                None
            };
            let rows = if aligned {
                let row = |cells: &Option<(Vec<AtomId>, Vec<AtomId>)>, atoms: &[AtomId]| match cells
                {
                    Some((a, b)) => vec![a.clone(), b.clone()],
                    None => vec![Vec::new(), atoms.to_vec()],
                };
                vec![row(&before_cells, &before), row(&after_cells, &after)]
            } else {
                vec![vec![before], vec![after]]
            };
            let array = make_environment(&mut model.tree, environment, rows);
            if aligned {
                if before_cells.is_none() {
                    set_provisional_row(&mut model.tree, array, 0, true);
                }
                if after_cells.is_none() {
                    set_provisional_row(&mut model.tree, array, 1, true);
                }
            }
            model.tree.set_children(parent, Some(&[array]), name);
            let col = if aligned && after_cells.is_none() {
                1
            } else {
                0
            };
            caret_at_first_of(model, array, 1, col);
        }
    }
    true
}

fn empty_environment_cell(model: &Model, c: Option<&Vec<AtomId>>) -> bool {
    c.is_none_or(|c| {
        c.iter().all(|&x| {
            matches!(
                model.tree.atom(x).type_,
                Some(AtomType::First | AtomType::Placeholder | AtomType::Prompt)
            )
        })
    })
}

/// amsmath's top-level displays and eqnarray (a list of lines).
fn is_display_environment(name: &str) -> bool {
    let base = name.strip_suffix('*').unwrap_or(name);
    matches!(
        base,
        "align" | "flalign" | "alignat" | "gather" | "multline" | "eqnarray"
    )
}

/// Whether an empty row of an array may go (kernelCanDeleteEmptyEnvironmentRow): lists of lines and cases give up
/// any empty row, a table every empty row but its first.
fn can_delete_empty_row(model: &Model, array: AtomId, row: usize) -> bool {
    let Some(a) = array_data(&model.tree, array) else {
        return false;
    };
    let name = a.environment_name.as_str();
    let list = matches!(name, "cases" | "dcases" | "rcases" | "aligned" | "gathered")
        || is_display_environment(name);
    if (!list && (row == 0 || name == "lines")) || a.row_count() <= 1 || row >= a.row_count() {
        return false;
    }
    (0..a.col_count()).all(|c| empty_environment_cell(model, a.cell(row, c)))
}

/// The empty row at the caret, if it may go (kernelEmptyEnvironmentRowInfo).
fn empty_row_at(model: &Model) -> Option<(AtomId, usize, usize)> {
    let array = parent_environment(model)?;
    let cursor = model.at(model.position())?;
    let candidates = [
        Some(cursor),
        right_sibling_of(model, cursor),
        crate::structures::left_sibling(&model.tree, cursor),
    ];
    let (row, col) = candidates
        .into_iter()
        .flatten()
        .find_map(|c| match cell_of(model, c) {
            Some((p, r, c)) if p == array => Some((r, c)),
            _ => None,
        })?;
    can_delete_empty_row(model, array, row).then_some((array, row, col))
}

fn right_sibling_of(model: &Model, atom: AtomId) -> Option<AtomId> {
    crate::structures::right_sibling(&model.tree, atom)
}

/// An aligned or gathered left with one row becomes its content (kernelCollapseSingleKernelMultilineRow).
fn collapse_single_row(model: &mut Model, array: AtomId) -> bool {
    let a = array_data(&model.tree, array).expect("an array");
    if !matches!(a.environment_name.as_str(), "aligned" | "gathered") || a.row_count() != 1 {
        return false;
    }
    let (Some(parent), Some(branch)) = (
        model.tree.atom(array).parent,
        model.tree.atom(array).parent_branch,
    ) else {
        return false;
    };
    let flattened: Vec<AtomId> = (0..a.col_count())
        .filter_map(|c| a.cell(0, c))
        .flatten()
        .copied()
        .filter(|&x| !model.tree.is(x, AtomType::First))
        .collect();
    match branch {
        Branch::Cell(r, c) => set_cell(&mut model.tree, parent, r, c, &flattened),
        Branch::Named(name) => {
            let siblings = model.tree.branch_atoms(parent, name);
            let index = siblings
                .iter()
                .position(|&x| x == array)
                .expect("in its branch");
            let replacement: Vec<AtomId> = siblings[..index]
                .iter()
                .chain(&flattened)
                .chain(&siblings[index + 1..])
                .copied()
                .filter(|&x| !model.tree.is(x, AtomType::First))
                .collect();
            model.tree.set_children(parent, Some(&replacement), name);
        }
    }
    let at = model.tree.atom_mut(array);
    at.parent = None;
    at.parent_branch = None;
    model.refresh_offsets();
    let o = match flattened.last() {
        Some(&l) => model.offset_of(l).expect("an atom"),
        None => model.position().min(model.last_offset()),
    };
    model.set_selection(o, o);
    true
}

/// Backspace or Delete in an empty row of an environment: the row goes as a whole (kernelDeleteEmptyEnvironmentRowAt).
pub fn delete_empty_row(model: &mut Model, forward: bool) -> bool {
    let Some((array, row, col)) = empty_row_at(model) else {
        return false;
    };
    let a = array_data(&model.tree, array).expect("an array");
    let collapse =
        matches!(a.environment_name.as_str(), "aligned" | "gathered") && a.row_count() == 2;
    typeset::parse::atoms::array_edit::remove_row(&mut model.tree, array, row);
    model.refresh_offsets();
    if collapse && collapse_single_row(model, array) {
        return true;
    }
    let a = array_data(&model.tree, array).expect("an array");
    let target_row = if forward {
        row.min(a.row_count() - 1)
    } else {
        row.saturating_sub(1)
    };
    let target_col = col.min(a.col_count().saturating_sub(1));
    set_position_in_cell(model, array, target_row, target_col, forward);
    true
}
