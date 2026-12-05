//! ArrayAtom (matrices, cases, aligned, array, tabular) and TableMarkAtom (rules and cell wrappers met at the
//! start of a row or cell). Ported from ui/kernel/src/kernel/atoms/array.ts.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use crate::parse::atom::{AtomId, AtomKind, AtomOptions, Tree};
use crate::parse::js::{num, number_to_string};
use crate::parse::serialize::{serialize_atoms, ToLatexOptions};
use crate::parse::tokenizer::join_latex;
use crate::parse::types::{AtomType, Branch, ColumnFormat, Dimension, GapValue, ParseMode};

/// What a cell's content is wrapped in, as written.
#[derive(Clone, Debug, PartialEq)]
pub enum CellWrapper {
    Multicolumn {
        columns: f64,
        spec: String,
    },
    Multirow {
        rows: String,
        width: String,
        vpos: Option<String>,
        bigstruts: Option<String>,
        vmove: Option<String>,
    },
    Hdotsfor {
        columns: f64,
        spacing: Option<String>,
    },
}

impl CellWrapper {
    pub fn command(&self) -> &'static str {
        match self {
            CellWrapper::Multicolumn { .. } => "\\multicolumn",
            CellWrapper::Multirow { .. } => "\\multirow",
            CellWrapper::Hdotsfor { .. } => "\\hdotsfor",
        }
    }

    /// The wrapper's LaTeX before its content argument (cellWrapperLatex).
    pub fn latex(&self) -> String {
        let opt = |x: &Option<String>| x.as_ref().map(|x| format!("[{x}]")).unwrap_or_default();
        match self {
            CellWrapper::Multicolumn { columns, spec } => {
                format!("\\multicolumn{{{}}}{{{spec}}}", number_to_string(*columns))
            }
            CellWrapper::Hdotsfor { columns, spacing } => {
                format!(
                    "\\hdotsfor{}{{{}}}",
                    opt(spacing),
                    number_to_string(*columns)
                )
            }
            CellWrapper::Multirow {
                rows,
                width,
                vpos,
                bigstruts,
                vmove,
            } => {
                format!(
                    "\\multirow{}{{{rows}}}{}{{{width}}}{}",
                    opt(vpos),
                    opt(bigstruts),
                    opt(vmove)
                )
            }
        }
    }

    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("command".into(), Value::String(self.command().into()));
        let mut put = |k: &str, v: &Option<String>| {
            if let Some(v) = v {
                m.insert(k.into(), Value::String(v.clone()));
            }
        };
        match self {
            CellWrapper::Multicolumn { columns, spec } => {
                put("spec", &Some(spec.clone()));
                m.insert("columns".into(), num(*columns));
            }
            CellWrapper::Hdotsfor { columns, spacing } => {
                put("spacing", spacing);
                m.insert("columns".into(), num(*columns));
            }
            CellWrapper::Multirow {
                rows,
                width,
                vpos,
                bigstruts,
                vmove,
            } => {
                put("rows", &Some(rows.clone()));
                put("width", &Some(width.clone()));
                put("vpos", vpos);
                put("bigstruts", bigstruts);
                put("vmove", vmove);
            }
        }
        Value::Object(m)
    }
}

/// The columns a cell spans (cellWrapperSpan).
pub fn cell_wrapper_span(wrappers: Option<&Vec<CellWrapper>>) -> usize {
    let mut span = 1.0f64;
    for w in wrappers.into_iter().flatten() {
        match w {
            CellWrapper::Multicolumn { columns, .. } | CellWrapper::Hdotsfor { columns, .. } => {
                span = columns.max(1.0);
            }
            CellWrapper::Multirow { .. } => {}
        }
    }
    span as usize
}

/// The data of an ArrayAtom.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayData {
    pub environment_name: String,
    /// rows of cells; `None` is a column a span covers; each cell starts with its `first` atom
    pub rows: Vec<Vec<Option<Vec<AtomId>>>>,
    /// the rules before each row, then the rules under the last row
    pub row_rules: Vec<Vec<String>>,
    pub col_spec: Option<String>,
    pub environment_arguments: Option<String>,
    pub row_gaps: Vec<Dimension>,
    pub arraystretch: Option<f64>,
    pub arraycolsep: Option<f64>,
    pub col_separation_type: Option<String>,
    pub left_delim: Option<String>,
    pub right_delim: Option<String>,
    pub mathstyle_name: Option<String>,
    pub col_format: Vec<ColumnFormat>,
    pub min_columns: usize,
    pub min_rows: usize,
    pub max_rows: f64,
    pub classes: Vec<String>,
    /// the rows of an aligned typed without an alignment point yet: written with `&` before their first relation
    pub provisional_align_rows: Vec<usize>,
}

/// The options of the ArrayAtom constructor.
#[derive(Clone, Debug, Default)]
pub struct ArrayOptions {
    pub is_root: bool,
    pub mathstyle_name: Option<String>,
    pub col_separation_type: Option<String>,
    pub left_delim: Option<String>,
    pub right_delim: Option<String>,
    pub arraystretch: Option<f64>,
    pub arraycolsep: Option<f64>,
    pub columns: Option<Vec<ColumnFormat>>,
    /// the column specification as written (the `source` scanColspec attaches to its columns)
    pub columns_source: Option<String>,
    pub min_columns: Option<usize>,
    pub max_columns: Option<usize>,
    pub min_rows: Option<usize>,
    pub max_rows: Option<f64>,
    pub display_equation_number: Option<bool>,
    pub bottom_rules: Option<usize>,
    pub environment_arguments: Option<String>,
    pub row_rules: Option<Vec<Vec<String>>>,
    pub col_spec: Option<String>,
    pub cell_wrappers: Option<Vec<(usize, usize, Vec<CellWrapper>)>>,
    pub mode: Option<ParseMode>,
    pub classes: Option<Vec<String>>,
}

/// The table entry of an environment.
fn environment(name: &str) -> Option<&'static crate::commands::Environment> {
    crate::parse::registry::registry()
        .environments
        .get(name)
        .map(|d| d.env)
}

impl ArrayData {
    /// Whether the rows are display lines (amsmath's display environments, and \displaylines' rows).
    pub fn is_multiline(&self) -> bool {
        self.environment_name == "lines"
            || environment(&self.environment_name).is_some_and(|e| e.display_lines)
    }
    /// The mode of a column (mathtools' cases* family sets its second column in text).
    pub fn column_mode(&self, col: usize, mode: ParseMode) -> ParseMode {
        if col == 1 && environment(&self.environment_name).is_some_and(|e| e.text_column()) {
            ParseMode::Text
        } else {
            mode
        }
    }
    /// The number of rules under the last row.
    pub fn bottom_rules(&self) -> usize {
        self.row_rules.get(self.rows.len()).map_or(0, Vec::len)
    }
}

pub fn array_data(tree: &Tree, id: AtomId) -> Option<&ArrayData> {
    match &tree.atom(id).kind {
        AtomKind::Array(a) => Some(a),
        _ => None,
    }
}

pub(super) fn new_first(tree: &mut Tree, mode: ParseMode) -> AtomId {
    tree.new_atom(AtomOptions {
        type_: Some(AtomType::First),
        mode: Some(mode),
        ..Default::default()
    })
}

pub(super) fn wrappers_of<'a>(
    tree: &'a Tree,
    cell: Option<&Vec<AtomId>>,
) -> Option<&'a Vec<CellWrapper>> {
    cell.and_then(|c| c.first())
        .and_then(|f| tree.cell_wrappers.get(f))
}

fn row_width(tree: &Tree, row: &[Vec<AtomId>]) -> usize {
    row.iter()
        .map(|cell| cell_wrapper_span(wrappers_of(tree, Some(cell))))
        .sum()
}

fn visible_atoms(tree: &Tree, cell: &[AtomId]) -> Vec<AtomId> {
    cell.iter()
        .copied()
        .filter(|&x| !tree.is(x, AtomType::First))
        .collect()
}

/// Where a provisional aligned row is split (kernelAutoAlignPoint): before its first relation, when everything is in
/// its second cell.
fn auto_align_point(tree: &Tree, a: &ArrayData, row: usize) -> Option<usize> {
    if a.environment_name != "aligned" || !a.provisional_align_rows.contains(&row) {
        return None;
    }
    let cells = a.rows.get(row)?;
    let visible = |c: Option<&Option<Vec<AtomId>>>| {
        visible_atoms(tree, c.and_then(|c| c.as_deref()).unwrap_or(&[]))
    };
    if !visible(cells.first()).is_empty()
        || cells.iter().skip(2).any(|c| !visible(Some(c)).is_empty())
    {
        return None;
    }
    if wrappers_of(tree, cells.get(1).and_then(|c| c.as_ref())).is_some_and(|w| !w.is_empty()) {
        return None;
    }
    let at = visible(cells.get(1))
        .iter()
        .position(|&x| tree.is(x, AtomType::Mrel) && tree.atom(x).mode != ParseMode::Text)?;
    (at > 0).then_some(at)
}

impl ArrayData {
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }
    pub fn col_count(&self) -> usize {
        self.rows.first().map_or(0, Vec::len)
    }
    /// The number of content columns the format allows (maxColumns).
    pub fn max_columns(&self) -> usize {
        self.col_format
            .iter()
            .filter(|c| matches!(c, ColumnFormat::Align(_)))
            .count()
    }
    pub fn cell(&self, row: usize, col: usize) -> Option<&Vec<AtomId>> {
        self.rows.get(row)?.get(col)?.as_ref()
    }
}

/// Create an ArrayAtom: the ArrayAtom constructor and normalizeCells.
pub fn new_array(
    tree: &mut Tree,
    env_name: &str,
    array: Vec<Vec<Vec<AtomId>>>,
    row_gaps: Vec<Dimension>,
    o: ArrayOptions,
) -> AtomId {
    let col_format = match &o.columns {
        Some(c) if c.is_empty() => vec![ColumnFormat::Align("l".into())],
        Some(c) => c.clone(),
        None => match o.min_columns {
            Some(n) if n > 0 => vec![ColumnFormat::Align("l".into()); n],
            _ => vec![ColumnFormat::Align("l".into()); 10],
        },
    };
    let data = ArrayData {
        environment_name: env_name.to_string(),
        rows: Vec::new(),
        row_rules: Vec::new(),
        col_spec: None,
        environment_arguments: o.environment_arguments.clone().filter(|s| !s.is_empty()),
        row_gaps: Vec::new(),
        arraystretch: None,
        arraycolsep: None,
        col_separation_type: None,
        left_delim: None,
        right_delim: None,
        mathstyle_name: None,
        col_format,
        min_columns: o.min_columns.unwrap_or(1),
        min_rows: o.min_rows.unwrap_or(1),
        max_rows: o.max_rows.unwrap_or(f64::INFINITY),
        classes: Vec::new(),
        provisional_align_rows: Vec::new(),
    };
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Array),
            is_root: o.is_root,
            mode: o.mode,
            ..Default::default()
        },
        AtomKind::Array(Box::new(data)),
    );
    let (rows, rule_list) = normalize_cells(tree, id, array, &o);
    let row_count = rows.len();
    let mut row_rules: Vec<Vec<String>> = match &o.row_rules {
        Some(rr) => (0..row_count)
            .map(|r| rr.get(r).cloned().unwrap_or_default())
            .collect(),
        None => rule_list[..rule_list.len() - 1].to_vec(),
    };
    let mut bottom = match o.row_rules.as_ref().and_then(|rr| rr.get(row_count)) {
        Some(b) => b.clone(),
        None => rule_list.last().cloned().unwrap_or_default(),
    };
    if o.row_rules.is_none() {
        bottom.extend(std::iter::repeat_n(
            "\\hline".to_string(),
            o.bottom_rules.unwrap_or(0),
        ));
    }
    row_rules.push(bottom);
    let col_spec = o.col_spec.clone().or(o.columns_source.clone());
    if let AtomKind::Array(a) = &mut tree.atom_mut(id).kind {
        a.rows = rows;
        a.row_rules = row_rules;
        a.col_spec = col_spec;
        a.row_gaps = row_gaps;
        a.arraycolsep = o.arraycolsep;
        a.col_separation_type = o.col_separation_type.clone();
        a.arraystretch = o.arraystretch;
        a.mathstyle_name = o.mathstyle_name.clone().filter(|s| !s.is_empty());
        a.left_delim = o.left_delim.clone().filter(|s| !s.is_empty());
        a.right_delim = o.right_delim.clone().filter(|s| !s.is_empty());
        a.classes = o.classes.clone().unwrap_or_default();
    }
    id
}

type Rows = Vec<Vec<Option<Vec<AtomId>>>>;

fn normalize_cells(
    tree: &mut Tree,
    id: AtomId,
    input: Vec<Vec<Vec<AtomId>>>,
    o: &ArrayOptions,
) -> (Rows, Vec<Vec<String>>) {
    let mode = tree.atom(id).mode;
    let (env, col_format, min_columns, multiline) = {
        let a = array_data(tree, id).expect("array");
        (
            a.environment_name.clone(),
            a.col_format.clone(),
            a.min_columns,
            a.is_multiline(),
        )
    };
    let text_column = environment(&env).is_some_and(|e| e.text_column());
    let column_mode = |col: usize| {
        if col == 1 && text_column {
            ParseMode::Text
        } else {
            mode
        }
    };

    // 0/ rules and wrappers leave the cells; each cell gets its `first` atom
    let mut rules_of: HashMap<AtomId, Vec<String>> = HashMap::new();
    let mut covered: HashSet<(usize, usize)> = HashSet::new();
    let mut json_wrappers: HashMap<(usize, usize), Vec<CellWrapper>> = HashMap::new();
    for (r, c, w) in o.cell_wrappers.iter().flatten() {
        json_wrappers.insert((*r, *c), w.clone());
        for k in 1..cell_wrapper_span(Some(w)) {
            covered.insert((*r, c + k));
        }
    }
    let mut cells: Vec<Vec<Vec<AtomId>>> = Vec::new();
    for (r, row) in input.into_iter().enumerate() {
        let mut result = Vec::new();
        for (c, cell) in row.into_iter().enumerate() {
            if covered.contains(&(r, c)) && cell.iter().all(|&x| tree.is(x, AtomType::First)) {
                continue;
            }
            let atoms: Vec<AtomId> = cell
                .iter()
                .copied()
                .filter(|&x| !tree.is(x, AtomType::First))
                .collect();
            let mut rules = Vec::new();
            let mut wrappers = json_wrappers.get(&(r, c)).cloned().unwrap_or_default();
            let mut k = 0;
            while k < atoms.len() {
                let x = atoms[k];
                let a = tree.atom(x);
                match &a.kind {
                    AtomKind::TableMark {
                        rule: Some(rule), ..
                    } if wrappers.is_empty() => rules.push(rule.clone()),
                    AtomKind::TableMark {
                        wrapper: Some(w), ..
                    } => wrappers.push(w.clone()),
                    _ if a.type_ == Some(AtomType::Error)
                        && a.command == "\\hline"
                        && c == 0
                        && wrappers.is_empty() =>
                    {
                        rules.push("\\hline".into())
                    }
                    _ => break,
                }
                k += 1;
            }
            let first = match cell.first() {
                Some(&f) if tree.is(f, AtomType::First) => f,
                _ => new_first(tree, mode),
            };
            if !rules.is_empty() {
                rules_of.insert(first, rules);
            }
            if !wrappers.is_empty() {
                tree.cell_wrappers.insert(first, wrappers);
            }
            let mut new_cell = vec![first];
            new_cell.extend_from_slice(&atoms[k..]);
            result.push(new_cell);
        }
        cells.push(result);
    }

    // 1/ fold rows longer than the column format, fill short ones, a `first` atom in every cell
    let mut max_col_count = col_format
        .iter()
        .filter(|c| matches!(c, ColumnFormat::Align(_)))
        .count();
    max_col_count = max_col_count.max(min_columns);
    let mut col_count = 0;
    let mut rows: Vec<Vec<Vec<AtomId>>> = Vec::new();
    for row in cells {
        col_count = col_count.max(row.len().min(max_col_count));
        let mut col_index = 0;
        while col_index < row.len() {
            let mut new_row = Vec::new();
            let last_col = row.len().min(col_index + max_col_count);
            while col_index < last_col {
                let m = column_mode(col_index % max_col_count.max(1));
                let cell = &row[col_index];
                let normalized = if cell.is_empty() {
                    vec![new_first(tree, m)]
                } else if !tree.is(cell[0], AtomType::First) {
                    let f = new_first(tree, m);
                    std::iter::once(f).chain(cell.iter().copied()).collect()
                } else {
                    cell.clone()
                };
                new_row.push(normalized);
                col_index += 1;
            }
            while new_row.len() < min_columns {
                new_row.push(vec![new_first(tree, mode)]);
            }
            rows.push(new_row);
        }
    }

    // 2/ a last empty row is no row (TeX); a last row of only rules is the rules under the row before
    let mut bottom_rules = Vec::new();
    if !multiline && rows.last().is_some_and(|r| r.len() == 1) {
        let last = rows.last().expect("row")[0].clone();
        let rules = rules_of.get(&last[0]).cloned().unwrap_or_default();
        let empty = last.len() == 1 && tree.is(last[0], AtomType::First);
        if empty
            && !tree.cell_wrappers.contains_key(&last[0])
            && (rules.is_empty() || rows.len() > 1)
        {
            bottom_rules = rules;
            rows.pop();
        }
    }
    for row in &rows {
        col_count = col_count.max(row_width(tree, row).min(max_col_count));
    }

    // 3/ fill out missing cells; the columns a span covers are no cells
    let mut result: Rows = Vec::new();
    for mut row in rows {
        let width = row_width(tree, &row);
        if width != col_count {
            for _ in width..col_count {
                let f = new_first(tree, mode);
                if multiline {
                    row.push(vec![f]);
                } else {
                    let p = super::placeholder::new_placeholder(tree, None, None);
                    row.push(vec![f, p]);
                }
            }
        }
        let mut spanned: Vec<Option<Vec<AtomId>>> = Vec::new();
        for cell in row {
            let span = cell_wrapper_span(wrappers_of(tree, Some(&cell)));
            spanned.push(Some(cell));
            let span = span.min((col_count + 1).saturating_sub(spanned.len()));
            for _ in 1..span {
                spanned.push(None);
            }
        }
        result.push(spanned);
    }

    // 4/ parents
    for (r, row) in result.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            for &element in cell.iter().flatten() {
                let a = tree.atom_mut(element);
                a.parent = Some(id);
                a.parent_branch = Some(Branch::Cell(r, c));
            }
        }
    }
    tree.set_dirty(id);

    let mut row_rules: Vec<Vec<String>> = result
        .iter()
        .map(|row| {
            row.first()
                .and_then(|c| c.as_ref())
                .and_then(|c| c.first())
                .and_then(|f| rules_of.get(f).cloned())
                .unwrap_or_default()
        })
        .collect();
    row_rules.push(bottom_rules);
    (result, row_rules)
}

/// A TableMarkAtom: type 'error', its command and verbatim LaTeX the rule or wrapper as written.
pub fn new_table_mark(
    tree: &mut Tree,
    rule: Option<String>,
    wrapper: Option<CellWrapper>,
) -> AtomId {
    let latex = match (&rule, &wrapper) {
        (Some(r), _) => r.clone(),
        (None, Some(w)) => w.latex(),
        _ => String::new(),
    };
    let command = {
        let b = latex.as_bytes();
        let n = if b.first() == Some(&b'\\') {
            1 + b[1..]
                .iter()
                .take_while(|c| c.is_ascii_alphabetic())
                .count()
        } else {
            0
        };
        if n > 1 {
            latex[..n].to_string()
        } else {
            latex.clone()
        }
    };
    tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Error),
            command: Some(command),
            verbatim_latex: Some(latex),
            ..Default::default()
        },
        AtomKind::TableMark { rule, wrapper },
    )
}

fn column_json(tree: &Tree, c: &ColumnFormat) -> Value {
    let mut m = Map::new();
    match c {
        ColumnFormat::Align(a) => {
            m.insert("align".into(), Value::String(a.clone()));
        }
        ColumnFormat::Separator(s) => {
            m.insert("separator".into(), Value::String(s.clone()));
        }
        ColumnFormat::Gap(GapValue::Width(w)) => {
            m.insert("gap".into(), num(*w));
        }
        ColumnFormat::Gap(GapValue::Atoms(atoms)) => {
            m.insert(
                "gap".into(),
                Value::Array(atoms.iter().map(|&x| tree.to_json(x)).collect()),
            );
        }
    }
    Value::Object(m)
}

/// The JSON of an ArrayAtom (ArrayAtom.toJson): the base JSON and the array's own keys.
pub fn array_json(tree: &Tree, id: AtomId, mut result: Map<String, Value>) -> Map<String, Value> {
    let Some(a) = array_data(tree, id) else {
        return result;
    };
    result.insert(
        "environmentName".into(),
        Value::String(a.environment_name.clone()),
    );
    let array: Vec<Value> = a
        .rows
        .iter()
        .map(|row| {
            Value::Array(
                row.iter()
                    .map(|cell| {
                        Value::Array(cell.iter().flatten().map(|&x| tree.to_json(x)).collect())
                    })
                    .collect(),
            )
        })
        .collect();
    result.insert("array".into(), Value::Array(array));
    result.insert(
        "rowGaps".into(),
        Value::Array(a.row_gaps.iter().map(Dimension::to_json).collect()),
    );
    result.insert(
        "columns".into(),
        Value::Array(a.col_format.iter().map(|c| column_json(tree, c)).collect()),
    );
    if let Some(t) = &a.col_separation_type {
        result.insert("colSeparationType".into(), Value::String(t.clone()));
    }
    if let Some(v) = a.arraystretch {
        result.insert("arraystretch".into(), num(v));
    }
    if let Some(v) = a.arraycolsep {
        result.insert("arraycolsep".into(), num(v));
    }
    if let Some(v) = &a.left_delim {
        result.insert("leftDelim".into(), Value::String(v.clone()));
    }
    if let Some(v) = &a.right_delim {
        result.insert("rightDelim".into(), Value::String(v.clone()));
    }
    if tree.atom(id).is_root {
        result.insert("isRoot".into(), Value::Bool(true));
    }
    result.insert("minColumns".into(), Value::from(a.min_columns as u64));
    result.insert("minRows".into(), Value::from(a.min_rows as u64));
    result.insert("maxRows".into(), num(a.max_rows));
    if let Some(v) = &a.mathstyle_name {
        result.insert("mathstyleName".into(), Value::String(v.clone()));
    }
    if a.bottom_rules() > 0 {
        result.insert("bottomRules".into(), Value::from(a.bottom_rules() as u64));
    }
    if let Some(v) = &a.environment_arguments {
        result.insert("environmentArguments".into(), Value::String(v.clone()));
    }
    if a.row_rules.iter().any(|r| !r.is_empty()) {
        result.insert(
            "rowRules".into(),
            Value::Array(
                a.row_rules
                    .iter()
                    .map(|r| Value::Array(r.iter().cloned().map(Value::String).collect()))
                    .collect(),
            ),
        );
    }
    if let Some(v) = &a.col_spec {
        result.insert("colSpec".into(), Value::String(v.clone()));
    }
    let mut wrappers = Vec::new();
    for (r, row) in a.rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            if let Some(w) = wrappers_of(tree, cell.as_ref()) {
                wrappers.push(Value::Array(vec![
                    Value::from(r as u64),
                    Value::from(c as u64),
                    Value::Array(w.iter().map(CellWrapper::to_json).collect()),
                ]));
            }
        }
    }
    if !wrappers.is_empty() {
        result.insert("cellWrappers".into(), Value::Array(wrappers));
    }
    if !a.classes.is_empty() {
        result.insert(
            "classes".into(),
            Value::Array(a.classes.iter().cloned().map(Value::String).collect()),
        );
    }
    result
}

fn serialize_cell(tree: &Tree, cell: &[AtomId], options: &ToLatexOptions, tabular: bool) -> String {
    let empty = Vec::new();
    let wrappers = wrappers_of(tree, Some(&cell.to_vec()))
        .unwrap_or(&empty)
        .clone();
    let text = tabular
        || wrappers
            .iter()
            .any(|w| matches!(w, CellWrapper::Multirow { .. }));
    let opts = if text {
        options.with_mode("text")
    } else {
        options.clone()
    };
    let mut latex = serialize_atoms(tree, cell, &opts);
    for w in wrappers.iter().rev() {
        let head = w.latex();
        latex = if matches!(w, CellWrapper::Hdotsfor { .. }) {
            if latex.trim().is_empty() {
                head
            } else {
                format!("{head} {latex}")
            }
        } else {
            format!("{head}{{{latex}}}")
        };
    }
    latex
}

/// ArrayAtom._serialize
pub fn array_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let Some(a) = array_data(tree, id) else {
        return String::new();
    };
    let mode = tree.atom(id).mode;
    let env = a.environment_name.as_str();
    let mut result: Vec<String> = Vec::new();
    if env == "lines" && a.rows.len() > 1 {
        result.push("\\displaylines{".into());
    } else if env != "lines" {
        result.push(format!("\\begin{{{env}}}"));
    }
    if let Some(args) = &a.environment_arguments {
        result.push(args.clone());
    }
    // the column specification argument (array, subarray, tabular)
    let spec = crate::parse::registry::registry()
        .environments
        .get(env)
        .is_some_and(|d| {
            d.params
                .iter()
                .any(|p| !p.is_optional && p.kind == "colspec")
        });
    if spec {
        result.push("{".into());
        if let Some(spec) = &a.col_spec {
            result.push(spec.clone());
        } else {
            for f in &a.col_format {
                match f {
                    ColumnFormat::Align(x) => result.push(x.clone()),
                    ColumnFormat::Separator(s) if s == "solid" => result.push("|".into()),
                    ColumnFormat::Separator(s) if s == "dashed" => result.push(":".into()),
                    _ => {}
                }
            }
        }
        result.push("}".into());
    }
    for (row, cells) in a.rows.iter().enumerate() {
        if let Some(rules) = a.row_rules.get(row).filter(|r| !r.is_empty()) {
            result.push(rules.concat() + " ");
        }
        let mut first_cell = true;
        // a row typed without an alignment point is written with `&` before its first relation
        let auto = auto_align_point(tree, a, row);
        for (col, cell) in cells.iter().enumerate() {
            let Some(cell) = cell else { continue };
            if !first_cell {
                result.push(" & ".into());
            }
            first_cell = false;
            if let Some(at) = auto.filter(|_| col < 2) {
                let visible = visible_atoms(tree, cells[1].as_deref().unwrap_or(&[]));
                let part = if col == 0 {
                    &visible[..at]
                } else {
                    &visible[at..]
                };
                result.push(serialize_atoms(tree, part, options));
                continue;
            }
            result.push(serialize_cell(
                tree,
                cell,
                options,
                environment(env).is_some_and(|e| e.cells == crate::commands::Mode::Text)
                    || a.column_mode(col, mode) == ParseMode::Text,
            ));
        }
        if row + 1 < a.rows.len() || a.bottom_rules() > 0 {
            match a.row_gaps.get(row) {
                Some(gap) if gap.dimension != 0.0 && !gap.dimension.is_nan() => {
                    result.push(format!(
                        "\\\\[{} {}] ",
                        number_to_string(gap.dimension),
                        gap.unit.as_deref().unwrap_or("pt")
                    ))
                }
                _ => result.push("\\\\ ".into()),
            }
        }
    }
    if a.bottom_rules() > 0 {
        result.push(a.row_rules[a.rows.len()].concat() + " ");
    }
    if env == "lines" && a.rows.len() > 1 {
        result.push("}".into());
    } else if env != "lines" {
        result.push(format!("\\end{{{env}}}"));
    }
    join_latex(&result)
}
