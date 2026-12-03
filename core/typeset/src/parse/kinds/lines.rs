//! The commands that behave like an environment (\displaylines, \substack, the physics matrices, \qq), with
//! \tag, \label, \notag and \intertext. Ported from ui/kernel/src/kernel/latex-commands/environments.ts.

use crate::parse::atom::{arg_atoms, AtomId, AtomKind, AtomOptions};
use crate::parse::atoms::{new_array, new_macro, new_macro_argument, ArrayOptions, MacroOptions};
use crate::parse::parser::{ParseLatexOptions, Parser};
use crate::parse::registry::{CreateAtomOptions, Function};
use crate::parse::serialize::{body_to_latex, ToLatexOptions};
use crate::parse::tokenizer::latex_command;
use crate::parse::types::{Argument, AtomType, BranchName, ColumnFormat, ParseMode};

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
pub(super) fn display_lines() -> Function {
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
                    left_delim: Some(".".into()),
                    right_delim: Some(".".into()),
                    columns: Some(vec![ColumnFormat::Align("l".into())]),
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

/// A brace group read as written and parsed between `open` and `close` (the physics matrices, \qq), written
/// back as `\name{group}`.
pub(super) fn wrapper(open: &'static str, close: &'static str) -> Function {
    Function::new()
        .parse(literal_group_argument)
        .create_atom(move |p, o| {
            let latex = format!("{open}{}{close}", string_arg(&o));
            let body = p.parse_latex(&latex, ParseLatexOptions::default());
            wrapped_macro(p, &o, body, 0)
        })
        .serialize(move |tree, id, options| {
            let command = &tree.atom(id).command;
            unwrap_expansion(command, body_to_latex(tree, id, options), open, close)
        })
}

const SUBSTACK_OPEN: &str = "\\begin{array}{c}";
const SUBSTACK_CLOSE: &str = "\\end{array}";

/// `\substack`: its argument slot holds the real array, so its rows can be reached.
pub(super) fn substack() -> Function {
    Function::new()
        .parse(literal_group_argument)
        .create_atom(|p, o| {
            let latex = format!("{SUBSTACK_OPEN}{}{SUBSTACK_CLOSE}", string_arg(&o));
            let array = p.parse_latex(&latex, ParseLatexOptions::default());
            let tracked = new_macro_argument(&mut p.tree, 1.0, array, None, Some(o.style.clone()));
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
        })
}

/// A line of text: amsmath's \tag (\tag{x} draws "(x)", \tag*{x} "x"), \intertext and mathtools'
/// \shortintertext (a line between the rows of an alignment).
pub(super) fn text_line() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let body = arg_atoms(o.arg(0));
            mord(p, o, Some(body), false)
        })
        .serialize(serialize_text_body)
}

/// `\label{name}`: draws nothing, kept for saving.
pub(super) fn label(name: &'static str) -> Function {
    Function::new()
        .create_atom(|p, o| mord(p, o, None, true))
        .serialize(move |tree, id, _| {
            let label = super::atom_arg(tree, id, 0)
                .and_then(Argument::as_str)
                .unwrap_or("")
                .to_string();
            latex_command(&format!("\\{name}"), &[&label])
        })
}

/// `\notag`, `\nonumber`: draw nothing, kept for saving.
pub(super) fn no_tag() -> Function {
    Function::new()
        .create_atom(|p, o| mord(p, o, None, true))
        .serialize(|tree, id, _| tree.atom(id).command.clone())
}
