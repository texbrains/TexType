//! The environments' atoms (matrices, cases, alignments, array, tabular...: each environment's entry in
//! crate::commands gives its kind), and the commands that behave like one (\displaylines, \substack, the physics
//! matrices, \qq), with \tag, \label, \notag and \intertext. Ported from
//! ui/kernel/src/kernel/latex-commands/environments.ts (environment-types.ts holds only notes and lists that
//! nothing reads).

use crate::commands::{Environment, Mode, Rows};
use crate::parse::atom::{arg_atoms, AtomId, AtomKind, AtomOptions};
use crate::parse::atoms::{new_array, new_macro, new_macro_argument, ArrayOptions, MacroOptions};
use crate::parse::js::trim;
use crate::parse::parser::{ParseLatexOptions, Parser, KERNEL_PHYSICS_MATRIX_WRAPPERS};
use crate::parse::registry::{
    CreateAtomOptions, EnvironmentDef, EnvironmentInput, Function, Registry,
};
use crate::parse::serialize::{body_to_latex, ToLatexOptions};
use crate::parse::tokenizer::latex_command;
use crate::parse::types::{
    Argument, AtomType, BranchName, ColumnFormat, GapValue, Param, ParseMode,
};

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
        Rows::One { center: false } => ArrayOptions {
            mathstyle_name: some("textstyle"),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            max_rows: Some(1.0),
            ..Default::default()
        },
        Rows::One { center: true } => ArrayOptions {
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
        Rows::Equation => ArrayOptions {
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
        Rows::Align { inner, full_width } => {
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
        Rows::Matrix { delims: None } => {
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

/// A brace group as written, the argument of the commands that wrap it in an environment ('' and an error
/// when none follows).
fn literal_group_argument(p: &mut Parser) -> Vec<Option<Argument>> {
    p.skip_whitespace();
    if p.peek() != Some("<{>") {
        p.on_error("missing-argument", None);
        return vec![Some(Argument::String(String::new()))];
    }
    vec![Some(Argument::String(p.scan_literal_group()))]
}

fn string_arg(o: &CreateAtomOptions) -> String {
    o.arg(0)
        .and_then(Argument::as_str)
        .unwrap_or("")
        .to_string()
}

/// A macro that keeps its argument as written and serializes from its expansion (`_serialize` of the
/// original, here the definition's serialize).
fn wrapped_macro(p: &mut Parser, o: &CreateAtomOptions, body: Vec<AtomId>, count: usize) -> AtomId {
    let argument = string_arg(o);
    let atom = new_macro(
        &mut p.tree,
        &o.command,
        MacroOptions {
            args: Some(format!("{{{argument}}}")),
            argument_count: if count > 0 { Some(count) } else { None },
            body,
            style: o.style.clone(),
            expand: Some(false),
            capture_selection: Some(false),
            ..Default::default()
        },
    );
    if let AtomKind::Macro(m) = &mut p.tree.atom_mut(atom).kind {
        m.defined_serialize = true;
    }
    atom
}

/// `command{inner}` when the expansion is `open inner close`, else the expansion.
fn unwrap_expansion(command: &str, expanded: String, open: &str, close: &str) -> String {
    if !expanded.starts_with(open) || !expanded.ends_with(close) {
        return expanded;
    }
    let inner = expanded
        .get(open.len()..expanded.len().saturating_sub(close.len()))
        .unwrap_or("");
    format!("{command}{{{inner}}}")
}

fn physics_wrapper(command: &str) -> (&'static str, &'static str) {
    let bare = command.get(1..).unwrap_or("");
    KERNEL_PHYSICS_MATRIX_WRAPPERS
        .iter()
        .find(|(k, _, _)| *k == bare)
        .map_or(("", ""), |&(_, open, close)| (open, close))
}

const SUBSTACK_OPEN: &str = "\\begin{array}{c}";
const SUBSTACK_CLOSE: &str = "\\end{array}";
const QQ_OPEN: &str = "\\quad\\text{";
const QQ_CLOSE: &str = "}\\quad";

/// An atom of type mord in math mode with the command's options (a tag, label or intertext).
fn mord(p: &mut Parser, o: CreateAtomOptions, body: Option<Vec<AtomId>>, capture: bool) -> AtomId {
    p.tree.new_atom(AtomOptions {
        type_: Some(AtomType::Mord),
        command: Some(o.command),
        style: Some(o.style),
        args: Some(o.args),
        mode: Some(ParseMode::Math),
        body,
        capture_selection: if capture { Some(true) } else { None },
        ..Default::default()
    })
}

/// `\cmd{body}` with the body as text.
fn serialize_text_body(tree: &crate::parse::atom::Tree, id: AtomId, o: &ToLatexOptions) -> String {
    latex_command(
        &tree.atom(id).command,
        &[&body_to_latex(tree, id, &o.with_mode("text"))],
    )
}

/// \displaylines: its content as the rows of a one-column array (each row an argument).
fn displaylines() -> Function {
    Function::new()
        .parse(|p| {
            p.skip_whitespace();
            if !p.match_token("<{>") {
                return Vec::new();
            }
            let mut lines: Vec<Option<Argument>> = Vec::new();
            let mut line: Vec<AtomId> = Vec::new();
            // the elements left of the command (they stay in the math list too)
            if !p.mathlist().is_empty() {
                let left = p.mathlist().clone();
                lines.push(Some(Argument::Atoms(left)));
            }
            p.begin_context(None, None, true, true);
            loop {
                if p.end() || p.match_token("<}>") {
                    break;
                }
                if p.match_column_separator() || p.match_row_separator() {
                    lines.push(Some(Argument::Atoms(std::mem::take(&mut line))));
                } else {
                    let atoms = p.scan_with(|t| {
                        matches!(t, "<}>" | "&" | "\\cr" | "\\\\" | "\\tabularnewline")
                    });
                    line.extend(atoms);
                }
            }
            p.end_context();
            lines.push(Some(Argument::Atoms(line)));
            // the elements right of the command
            let rhs = p.scan();
            if !rhs.is_empty() {
                lines.push(Some(Argument::Atoms(rhs)));
            }
            lines
        })
        .create_atom(|p, o| {
            let rows: Vec<Vec<Vec<AtomId>>> =
                o.args.iter().map(|a| vec![arg_atoms(a.as_ref())]).collect();
            new_array(
                &mut p.tree,
                "lines",
                rows,
                Vec::new(),
                ArrayOptions {
                    left_delim: some("."),
                    right_delim: some("."),
                    columns: Some(vec![align("l")]),
                    classes: Some(vec!["ML__multiline_environment".into()]),
                    is_root: true,
                    min_columns: Some(1),
                    max_columns: Some(1),
                    min_rows: Some(1),
                    ..Default::default()
                },
            )
        })
}

/// Register the commands of environments.ts, in its order (the environments are entries of crate::commands).
pub fn register(r: &mut Registry) {
    r.define_function(&["displaylines"], "", displaylines());

    // physics' matrix shorthands: a real tabular parse of the argument in its environment
    let names: Vec<&str> = KERNEL_PHYSICS_MATRIX_WRAPPERS
        .iter()
        .map(|(k, _, _)| *k)
        .collect();
    r.define_function(
        &names,
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .parse(literal_group_argument)
            .create_atom(|p, o| {
                let (open, close) = physics_wrapper(&o.command);
                let latex = format!("{open}{}{close}", string_arg(&o));
                let body = p.parse_latex(&latex, ParseLatexOptions::default());
                wrapped_macro(p, &o, body, 0)
            })
            .serialize(|tree, id, options| {
                let command = &tree.atom(id).command;
                let (open, close) = physics_wrapper(command);
                unwrap_expansion(command, body_to_latex(tree, id, options), open, close)
            }),
    );

    // \substack: its argument slot holds the real array, so its rows can be reached
    r.define_function(
        &["substack"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .parse(literal_group_argument)
            .create_atom(|p, o| {
                let latex = format!("{SUBSTACK_OPEN}{}{SUBSTACK_CLOSE}", string_arg(&o));
                let array = p.parse_latex(&latex, ParseLatexOptions::default());
                let tracked =
                    new_macro_argument(&mut p.tree, 1.0, array, None, Some(o.style.clone()));
                wrapped_macro(p, &o, vec![tracked], 1)
            })
            .serialize(|tree, id, options| {
                let tracked = tree
                    .branch_atoms(id, BranchName::Body)
                    .into_iter()
                    .find(|&x| tree.is(x, AtomType::MacroArgument));
                let expanded = body_to_latex(tree, tracked.unwrap_or(id), options);
                unwrap_expansion(
                    &tree.atom(id).command,
                    expanded,
                    SUBSTACK_OPEN,
                    SUBSTACK_CLOSE,
                )
            }),
    );

    // \qq and \qqtext: a text argument between quads
    r.define_function(
        &["qq", "qqtext"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .parse(literal_group_argument)
            .create_atom(|p, o| {
                let latex = format!("{QQ_OPEN}{}{QQ_CLOSE}", string_arg(&o));
                let body = p.parse_latex(&latex, ParseLatexOptions::default());
                wrapped_macro(p, &o, body, 0)
            })
            .serialize(|tree, id, options| {
                let command = &tree.atom(id).command;
                unwrap_expansion(command, body_to_latex(tree, id, options), QQ_OPEN, QQ_CLOSE)
            }),
    );

    // amsmath's tags and labels: \tag{x} draws "(x)", \tag*{x} "x" (text); \label, \notag and \nonumber draw
    // nothing and are kept for saving
    r.define_function(
        &["tag", "tag*"],
        "{:text}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let body = arg_atoms(o.arg(0));
                mord(p, o, Some(body), false)
            })
            .serialize(serialize_text_body),
    );
    r.define_function(
        &["label"],
        "{:string}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| mord(p, o, None, true))
            .serialize(|tree, id, _| {
                let label = tree
                    .atom(id)
                    .args
                    .as_ref()
                    .and_then(|a| a.first())
                    .and_then(Option::as_ref)
                    .and_then(Argument::as_str)
                    .unwrap_or("")
                    .to_string();
                latex_command("\\label", &[&label])
            }),
    );
    r.define_function(
        &["notag", "nonumber"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| mord(p, o, None, true))
            .serialize(|tree, id, _| tree.atom(id).command.clone()),
    );
    // amsmath's \intertext and mathtools' \shortintertext: a line of text between the rows of an alignment
    r.define_function(
        &["intertext", "shortintertext"],
        "{:text}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let body = arg_atoms(o.arg(0));
                mord(p, o, Some(body), false)
            })
            .serialize(serialize_text_body),
    );
}
