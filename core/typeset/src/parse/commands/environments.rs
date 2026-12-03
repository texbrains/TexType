//! The environments (matrices, cases, alignments, array, tabular...) and the commands that behave like one
//! (\displaylines, \substack, the physics matrices, \qq), with \tag, \label, \notag and \intertext. Ported from
//! ui/kernel/src/kernel/latex-commands/environments.ts (environment-types.ts holds only notes and lists that
//! nothing reads).

use crate::parse::atom::{arg_atoms, AtomId, AtomKind, AtomOptions};
use crate::parse::atoms::{new_array, new_macro, new_macro_argument, ArrayOptions, MacroOptions};
use crate::parse::js::trim;
use crate::parse::parser::{ParseLatexOptions, Parser, KERNEL_PHYSICS_MATRIX_WRAPPERS};
use crate::parse::registry::{CreateAtomOptions, EnvironmentInput, Function, Registry};
use crate::parse::serialize::{body_to_latex, ToLatexOptions};
use crate::parse::tokenizer::latex_command;
use crate::parse::types::{Argument, AtomType, BranchName, ColumnFormat, GapValue, ParseMode};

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

/// makeEnvironment: the environment's ArrayAtom, with the arguments read after `\begin{name}` as written.
fn make_environment(p: &mut Parser, input: EnvironmentInput) -> Option<AtomId> {
    let written = environment_arguments(&input.name, &input.args);
    let mut o = environment_options(&input);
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

/// The LaTeX of the arguments the parser read for these environments.
fn environment_arguments(name: &str, args: &[Option<Argument>]) -> String {
    let text = |i: usize| match args.get(i).and_then(Option::as_ref) {
        Some(Argument::String(s)) => trim(s).to_string(),
        _ => String::new(),
    };
    let bracket = |s: String| {
        if s.is_empty() {
            String::new()
        } else {
            format!("[{s}]")
        }
    };
    match name {
        "aligned" | "gathered" | "matrix*" | "pmatrix*" | "bmatrix*" | "Bmatrix*" | "vmatrix*"
        | "Vmatrix*" => bracket(text(0)),
        "alignedat" => format!("{}{{{}}}", bracket(text(0)), text(1)),
        "alignat" | "alignat*" => format!("{{{}}}", text(0)),
        _ => String::new(),
    }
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

/// The options of each environment's ArrayAtom (makeEnvironmentAtom).
fn environment_options(input: &EnvironmentInput) -> ArrayOptions {
    let name = input.name.as_str();
    let arg0 = input.args.first().and_then(Option::as_ref);
    let max = input.max_matrix_cols;
    let matrix = |left: &str, right: &str| {
        let mut o = ArrayOptions {
            mathstyle_name: some("textstyle"),
            left_delim: some(left),
            right_delim: some(right),
            ..Default::default()
        };
        default_columns(arg0, max, &mut o);
        o
    };
    match name {
        "math" | "displaymath" => ArrayOptions {
            mathstyle_name: some("textstyle"),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            max_rows: Some(1.0),
            ..Default::default()
        },
        "center" => ArrayOptions {
            columns: Some(vec![align("c")]),
            classes: Some(vec!["ML__center_environment".into()]),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            max_rows: Some(1.0),
            ..Default::default()
        },
        "multline" | "multline*" => ArrayOptions {
            columns: Some(vec![align("m")]),
            left_delim: some("."),
            right_delim: some("."),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            ..Default::default()
        },
        "split" => ArrayOptions {
            columns: Some(vec![align("r"), align("l")]),
            min_columns: Some(2),
            min_rows: Some(1),
            is_root: false,
            ..Default::default()
        },
        "gather" | "gather*" => ArrayOptions {
            columns: Some(vec![gap(0.25), align("c"), gap(0.0)]),
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            is_root: true,
            classes: Some(vec!["ML__gather_environment".into()]),
            ..Default::default()
        },
        "gathered" => ArrayOptions {
            columns: Some(vec![gap(0.25), align("c"), gap(0.0)]),
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            ..Default::default()
        },
        "equation" | "equation*" | "subequations" => ArrayOptions {
            columns: Some(vec![align("c")]),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            ..Default::default()
        },
        "subarray" => {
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
        "align" | "align*" | "flalign" | "flalign*" | "alignat" | "alignat*" | "alignedat"
        | "aligned" => {
            let col_count = input.array.iter().map(Vec::len).max().unwrap_or(0);
            let mut columns = vec![gap(0.0), align("r"), gap(0.25), align("l")];
            let mut i = 2;
            while i < col_count {
                columns.extend([gap(1.0), align("r"), gap(0.25), align("l")]);
                i += 2;
            }
            columns.push(gap(0.0));
            let inner = name == "aligned" || name == "alignedat";
            ArrayOptions {
                arraycolsep: Some(0.0),
                columns: Some(columns),
                min_columns: Some(2),
                min_rows: Some(1),
                is_root: !inner,
                classes: Some(if name.starts_with("align") && !inner {
                    vec!["ML__align_environment".into()]
                } else {
                    Vec::new()
                }),
                ..Default::default()
            }
        }
        "eqnarray" | "eqnarray*" => ArrayOptions {
            arraycolsep: Some(0.0),
            columns: Some(vec![gap(0.0), align("r"), align("c"), align("l")]),
            min_columns: Some(3),
            max_columns: Some(3),
            min_rows: Some(1),
            is_root: true,
            classes: Some(vec!["ML__eqnarray_environment".into()]),
            ..Default::default()
        },
        "pmatrix" | "pmatrix*" => matrix("(", ")"),
        "bmatrix" | "bmatrix*" => matrix("[", "]"),
        "Bmatrix" | "Bmatrix*" => matrix("\\lbrace", "\\rbrace"),
        "vmatrix" | "vmatrix*" => matrix("\\vert", "\\vert"),
        "Vmatrix" | "Vmatrix*" => matrix("\\Vert", "\\Vert"),
        // a fence, even a null one, keeps the gaps at the start and end out
        "matrix" | "matrix*" => matrix(".", "."),
        "smallmatrix" | "smallmatrix*" => {
            let mut o = ArrayOptions {
                mathstyle_name: some("scriptstyle"),
                col_separation_type: some("small"),
                arraystretch: Some(0.5),
                ..Default::default()
            };
            default_columns(arg0, max, &mut o);
            o
        }
        "cases" | "dcases" | "cases*" | "dcases*" => ArrayOptions {
            mathstyle_name: some(if name.starts_with("dcases") {
                "displaystyle"
            } else {
                "textstyle"
            }),
            arraystretch: Some(1.2),
            left_delim: some("\\lbrace"),
            right_delim: some("."),
            columns: Some(cases_columns()),
            ..Default::default()
        },
        "rcases" | "rcases*" | "drcases" | "drcases*" => ArrayOptions {
            mathstyle_name: some(if name.starts_with('d') {
                "displaystyle"
            } else {
                "textstyle"
            }),
            arraystretch: Some(1.2),
            left_delim: some("."),
            right_delim: some("\\rbrace"),
            columns: Some(cases_columns()),
            ..Default::default()
        },
        "lines" => ArrayOptions {
            left_delim: some("."),
            right_delim: some("."),
            columns: Some(vec![align("l")]),
            is_root: true,
            min_columns: Some(1),
            max_columns: Some(1),
            min_rows: Some(1),
            ..Default::default()
        },
        _ => ArrayOptions {
            mathstyle_name: some("textstyle"),
            ..Default::default()
        },
    }
}

/// An array or tabular: the columns of its specification argument.
fn tabular(p: &mut Parser, input: EnvironmentInput, mode: Option<ParseMode>) -> Option<AtomId> {
    let mut o = ArrayOptions {
        mode,
        ..Default::default()
    };
    if let Some((columns, source)) = colspec(input.args.first().and_then(Option::as_ref)) {
        o.columns = Some(columns);
        o.columns_source = source;
    }
    if mode.is_none() {
        o.mathstyle_name = some("textstyle");
    }
    Some(new_array(
        &mut p.tree,
        &input.name,
        input.array,
        input.row_gaps,
        o,
    ))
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

/// Register the definitions of environments.ts, in its order.
pub fn register(r: &mut Registry) {
    // the older \(...\) and \[...\]
    r.define_root_environment(&["math", "displaymath"], make_environment, false, "");
    // a text environment, here with math content too
    r.define_root_environment(&["center"], make_environment, false, "");
    // long formulas: the first line left, the last right, the others centered
    r.define_tabular_environment(&["multline", "multline*"], "", make_environment);
    r.define_function(&["displaylines"], "", displaylines());
    r.define_tabular_environment(&["split"], "", make_environment);
    r.define_tabular_environment(&["gather", "gather*", "gathered"], "", make_environment);
    r.define_tabular_environment(
        &["equation", "equation*", "subequations"],
        "",
        make_environment,
    );
    r.define_root_environment(&["align", "align*", "eqnarray"], make_environment, true, "");
    r.define_tabular_environment(&["aligned"], "", make_environment);
    // amsmath's other display alignments (alignat's argument is its number of column pairs)
    r.define_root_environment(
        &["eqnarray*", "flalign", "flalign*"],
        make_environment,
        true,
        "",
    );
    r.define_root_environment(
        &["alignat", "alignat*"],
        make_environment,
        true,
        "{:string}",
    );
    // aligned, gathered and alignedat take amsmath's vertical position [t], [b] or [c]
    r.define_tabular_environment(&["aligned", "gathered"], "[:string]", make_environment);
    r.define_tabular_environment(&["alignedat"], "[:string]{:string}", make_environment);
    r.define_tabular_environment(&["array"], "{columns:colspec}", |p, input| {
        tabular(p, input, None)
    });
    r.define_tabular_environment(
        &[
            "matrix", "pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix", "matrix*", "pmatrix*",
            "bmatrix*", "Bmatrix*", "vmatrix*", "Vmatrix*",
        ],
        "[columns:colspec]",
        make_environment,
    );
    r.define_tabular_environment(
        &["smallmatrix", "smallmatrix*"],
        "[columns:colspec]",
        make_environment,
    );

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

    r.define_tabular_environment(&["cases", "dcases", "rcases"], "", make_environment);
    // mathtools' other cases (the starred ones set their second column as text) and amsmath's subarray
    r.define_tabular_environment(
        &["cases*", "dcases*", "rcases*", "drcases", "drcases*"],
        "",
        make_environment,
    );
    r.define_tabular_environment(&["subarray"], "{columns:colspec}", make_environment);
    // mathtools' starred matrices take one alignment for every column, not a column specification
    r.define_tabular_environment(
        &[
            "matrix*", "pmatrix*", "bmatrix*", "Bmatrix*", "vmatrix*", "Vmatrix*",
        ],
        "[:string]",
        make_environment,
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
    // LaTeX's tabular (\text{\begin{tabular}{|l|r|}...}): its cells are text
    r.define_tabular_environment(&["tabular"], "{columns:colspec}", |p, input| {
        tabular(p, input, Some(ParseMode::Text))
    });
}
