//! The environments' atoms (matrices, cases, alignments, array, tabular...: each environment's entry in
//! crate::commands gives its kind). Ported from
//! ui/kernel/src/kernel/latex-commands/environments.ts (environment-types.ts holds only notes and lists that
//! nothing reads).

use crate::commands::{Environment, Mode, Rows};
use crate::parse::atom::AtomId;
use crate::parse::atoms::{new_array, ArrayOptions};
use crate::parse::js::trim;
use crate::parse::parser::Parser;
use crate::parse::registry::{EnvironmentDef, EnvironmentInput};
use crate::parse::types::{Argument, ColumnFormat, GapValue, Param, ParseMode};

fn align(a: &str) -> ColumnFormat {
    ColumnFormat::Align(a.into())
}

fn gap(w: f64) -> ColumnFormat {
    ColumnFormat::Gap(GapValue::Width(w))
}

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

/// The columns of a column specification argument and the specification as written.
fn colspec(arg: Option<&Argument>) -> Option<(Vec<ColumnFormat>, Option<String>)> {
    match arg {
        Some(Argument::ColSpec(c)) => Some((c.columns.clone(), c.source.clone())),
        _ => None,
    }
}

/// makeEnvironment: the environment's ArrayAtom, by its kind, with the arguments read after `\begin{name}` as
/// written.
pub fn create(p: &mut Parser, def: &EnvironmentDef, input: EnvironmentInput) -> Option<AtomId> {
    let written = environment_arguments(&def.params, &input.args);
    let mut o = environment_options(def.env, &input);
    if !written.is_empty() {
        o.environment_arguments = Some(written);
    }
    Some(new_array(
        &mut p.tree,
        &input.name,
        input.array,
        input.row_gaps,
        o,
    ))
}

/// An environment the editor makes around atoms it already has (makeEnvironment without arguments): rows of cells.
pub fn make(
    tree: &mut crate::parse::atom::Tree,
    name: &str,
    rows: Vec<Vec<Vec<AtomId>>>,
) -> AtomId {
    // the editor's lines (a root split into rows)
    if name == "lines" {
        let o = ArrayOptions {
            left_delim: Some(".".into()),
            right_delim: Some(".".into()),
            columns: Some(vec![crate::parse::types::ColumnFormat::Align("l".into())]),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            ..Default::default()
        };
        return new_array(tree, name, rows, Vec::new(), o);
    }
    let def = crate::parse::registry::registry()
        .environment(name)
        .expect("a known environment");
    let input = crate::parse::registry::EnvironmentInput {
        name: name.to_string(),
        array: rows,
        row_gaps: Vec::new(),
        args: Vec::new(),
        max_matrix_cols: crate::parse::context::Context::default_context().max_matrix_cols,
    };
    let o = environment_options(def.env, &input);
    new_array(tree, name, input.array, input.row_gaps, o)
}

/// The LaTeX of the arguments read as text (`string` and `position` slots): an optional one in brackets when not
/// empty, a required one in braces. Column specifications are written with the columns.
fn environment_arguments(params: &[Param], args: &[Option<Argument>]) -> String {
    let mut written = String::new();
    for (i, param) in params.iter().enumerate() {
        if param.kind != "string" && param.kind != "position" {
            continue;
        }
        let text = match args.get(i).and_then(Option::as_ref) {
            Some(Argument::String(s)) => trim(s).to_string(),
            _ => String::new(),
        };
        if !param.is_optional {
            written += &format!("{{{text}}}");
        } else if !text.is_empty() {
            written += &format!("[{text}]");
        }
    }
    written
}

/// A matrix's columns: those of its column specification, else `max` columns of one alignment (mathtools'
/// `matrix*[r]`) or centered.
fn default_columns(arg: Option<&Argument>, max: usize, o: &mut ArrayOptions) {
    match arg {
        Some(Argument::String(s)) => {
            let a = trim(s);
            let a = if a == "l" || a == "r" { a } else { "c" };
            o.columns = Some(vec![align(a); max]);
        }
        Some(Argument::ColSpec(c)) => {
            o.columns = Some(c.columns.clone());
            o.columns_source = c.source.clone();
        }
        _ => o.columns = Some(vec![align("c"); max]),
    }
}

/// The columns of the cases environments: `l`, then a gap and `l`, ten columns.
fn cases_columns() -> Vec<ColumnFormat> {
    let mut columns = Vec::new();
    for i in 0..10 {
        if i > 0 {
            columns.push(gap(1.0));
        }
        columns.push(align("l"));
    }
    columns
}

/// The options of each kind's ArrayAtom (makeEnvironmentAtom).
fn environment_options(env: &Environment, input: &EnvironmentInput) -> ArrayOptions {
    let arg0 = input.args.first().and_then(Option::as_ref);
    let max = input.max_matrix_cols;
    match env.rows {
        Rows::One { center: false, .. } => ArrayOptions {
            mathstyle_name: some("textstyle"),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            max_rows: Some(1.0),
            ..Default::default()
        },
        Rows::One { center: true, .. } => ArrayOptions {
            columns: Some(vec![align("c")]),
            classes: Some(vec!["ML__center_environment".into()]),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            max_rows: Some(1.0),
            ..Default::default()
        },
        Rows::Multline => ArrayOptions {
            columns: Some(vec![align("m")]),
            left_delim: some("."),
            right_delim: some("."),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            ..Default::default()
        },
        Rows::Split => ArrayOptions {
            columns: Some(vec![align("r"), align("l")]),
            min_columns: Some(2),
            min_rows: Some(1),
            is_root: false,
            ..Default::default()
        },
        Rows::Gather { inner } => ArrayOptions {
            columns: Some(vec![gap(0.25), align("c"), gap(0.0)]),
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            is_root: !inner,
            classes: (!inner).then(|| vec!["ML__gather_environment".into()]),
            ..Default::default()
        },
        Rows::Equation { .. } => ArrayOptions {
            columns: Some(vec![align("c")]),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            ..Default::default()
        },
        Rows::Subarray => {
            let mut o = ArrayOptions {
                mathstyle_name: some("scriptstyle"),
                min_columns: Some(1),
                max_columns: Some(1),
                min_rows: Some(1),
                ..Default::default()
            };
            match colspec(arg0) {
                Some((columns, source)) => {
                    o.columns = Some(columns);
                    o.columns_source = source;
                }
                None => o.columns = Some(vec![align("c")]),
            }
            o
        }
        // amsmath's alignments keep every column pair (`x&=1&y&=2`), as aligned does
        Rows::Align {
            inner, full_width, ..
        } => {
            let col_count = input.array.iter().map(Vec::len).max().unwrap_or(0);
            let mut columns = vec![gap(0.0), align("r"), gap(0.25), align("l")];
            let mut i = 2;
            while i < col_count {
                columns.extend([gap(1.0), align("r"), gap(0.25), align("l")]);
                i += 2;
            }
            columns.push(gap(0.0));
            ArrayOptions {
                arraycolsep: Some(0.0),
                columns: Some(columns),
                min_columns: Some(2),
                min_rows: Some(1),
                is_root: !inner,
                classes: Some(if !inner && !full_width {
                    vec!["ML__align_environment".into()]
                } else {
                    Vec::new()
                }),
                ..Default::default()
            }
        }
        Rows::Eqnarray => ArrayOptions {
            arraycolsep: Some(0.0),
            columns: Some(vec![gap(0.0), align("r"), align("c"), align("l")]),
            min_columns: Some(3),
            max_columns: Some(3),
            min_rows: Some(1),
            is_root: true,
            classes: Some(vec!["ML__eqnarray_environment".into()]),
            ..Default::default()
        },
        // a fence, even a null one, keeps the gaps at the start and end out
        Rows::Matrix {
            delims: Some((left, right)),
            ..
        } => {
            let mut o = ArrayOptions {
                mathstyle_name: some("textstyle"),
                left_delim: some(left),
                right_delim: some(right),
                ..Default::default()
            };
            default_columns(arg0, max, &mut o);
            o
        }
        Rows::Matrix { delims: None, .. } => {
            let mut o = ArrayOptions {
                mathstyle_name: some("scriptstyle"),
                col_separation_type: some("small"),
                arraystretch: Some(0.5),
                ..Default::default()
            };
            default_columns(arg0, max, &mut o);
            o
        }
        Rows::Cases { right, display, .. } => ArrayOptions {
            mathstyle_name: some(if display { "displaystyle" } else { "textstyle" }),
            arraystretch: Some(1.2),
            left_delim: some(if right { "." } else { "\\lbrace" }),
            right_delim: some(if right { "\\rbrace" } else { "." }),
            columns: Some(cases_columns()),
            ..Default::default()
        },
        // array and tabular: the columns of the specification argument; tabular's cells are text
        Rows::Array => {
            let text = env.cells == Mode::Text;
            let mut o = ArrayOptions {
                mode: text.then_some(ParseMode::Text),
                mathstyle_name: if text { None } else { some("textstyle") },
                ..Default::default()
            };
            if let Some((columns, source)) = colspec(arg0) {
                o.columns = Some(columns);
                o.columns_source = source;
            }
            o
        }
    }
}
