//! Lines, stacks, stretchy symbols over or under a body (\overrightarrow, \underbrace), arrows with labels
//! (\xrightarrow) and mathtools' brackets. Ported from ui/kernel/src/kernel/latex-commands/styling.ts,
//! extensible-symbols.ts and kernel-commands.ts.

use super::boxes::with_options;
use super::{arg, atom_options, name, plain_atom};
use crate::commands::kinds::Stack;
use crate::commands::Class;
use crate::parse::atom::{AtomId, AtomOptions, Tree};
use crate::parse::atoms::{new_overunder, OverunderOptions};
use crate::parse::delimiters::atoms_box_type;
use crate::parse::registry::{CreateAtomOptions, Function};
use crate::parse::serialize::{body_to_latex, branch_to_latex, supsub_to_latex, ToLatexOptions};
use crate::parse::tokenizer::latex_command;
use crate::parse::types::{AtomType, BranchName, Limits};

/// `\overline`, `\underline`
pub(super) fn line() -> Function {
    Function::new().create_atom(|p, o| {
        let body = arg(&o, 0);
        plain_atom(p, &o, None, Some(body))
    })
}

fn overunder(o: &CreateAtomOptions) -> OverunderOptions {
    OverunderOptions {
        mode: Some(o.mode),
        command: Some(o.command.clone()),
        style: Some(o.style.clone()),
        skip_boundary: Some(false),
        ..Default::default()
    }
}

fn serialize_stack(
    first: BranchName,
) -> impl Fn(&Tree, AtomId, &ToLatexOptions) -> String + Send + Sync + 'static {
    move |tree, id, options| {
        latex_command(
            &tree.atom(id).command,
            &[
                &branch_to_latex(tree, id, first, options),
                &body_to_latex(tree, id, options),
            ],
        )
    }
}

/// `\overset{a}{x}`, `\underset{b}{x}`, `\overunderset{a}{b}{x}`; `\stackrel[b]{a}{x}` and `\stackbin` give the
/// class of the result (obsolete: \overset and \underset find it).
pub(super) fn stack(form: Stack) -> Function {
    let first = match form {
        Stack::Over | Stack::Class(_) => BranchName::Above,
        Stack::Under | Stack::Both => BranchName::Below,
    };
    Function::new()
        .create_atom(move |p, o| {
            let options = match form {
                Stack::Class(class) => OverunderOptions {
                    body: Some(arg(&o, 2)),
                    above: Some(arg(&o, 1)),
                    below: Some(arg(&o, 0)),
                    box_type: Some(class.into()),
                    ..overunder(&o)
                },
                _ => {
                    let base = if form == Stack::Both { 2 } else { 1 };
                    let body = arg(&o, base);
                    let box_type = atoms_box_type(&p.tree, &body).to_string();
                    let (above, below) = match form {
                        Stack::Over => (Some(arg(&o, 0)), None),
                        Stack::Under => (None, Some(arg(&o, 0))),
                        _ => (Some(arg(&o, 0)), Some(arg(&o, 1))),
                    };
                    OverunderOptions {
                        above,
                        below,
                        body: Some(body),
                        box_type: Some(box_type),
                        ..overunder(&o)
                    }
                }
            };
            new_overunder(&mut p.tree, options)
        })
        .serialize(serialize_stack(first))
}

/// A stretchy symbol over or under the body, its picture named after the command.
pub(super) fn over_arrow(under: bool, class: Class) -> Function {
    let box_type = if class == Class::Ord { "ord" } else { "rel" };
    Function::new().create_atom(move |p, o| {
        let svg = Some(name(&o.command).to_string());
        let (svg_above, svg_below) = if under { (None, svg) } else { (svg, None) };
        new_overunder(
            &mut p.tree,
            OverunderOptions {
                mode: Some(o.mode),
                command: Some(o.command.clone()),
                style: Some(o.style.clone()),
                body: Some(arg(&o, 0)),
                skip_boundary: Some(false),
                supsub_placement: Some(Limits::OverUnder),
                padded_body: Some(true),
                box_type: Some(box_type.into()),
                svg_above,
                svg_below,
                ..Default::default()
            },
        )
    })
}

/// An arrow with labels, its picture named after the command; the label above may be left out (\xtofrom).
pub(super) fn extensible_arrow() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let above = arg(&o, 1);
            let above = (!above.is_empty()).then_some(above);
            new_overunder(
                &mut p.tree,
                OverunderOptions {
                    mode: Some(o.mode),
                    command: Some(o.command.clone()),
                    style: Some(o.style.clone()),
                    svg_body: Some(name(&o.command).to_string()),
                    above,
                    below: Some(arg(&o, 0)),
                    skip_boundary: Some(false),
                    supsub_placement: Some(Limits::OverUnder),
                    padded_body: Some(true),
                    padded_labels: Some(true),
                    box_type: Some("rel".into()),
                    ..Default::default()
                },
            )
        })
        .serialize(|tree, id, options| {
            let below = if tree.has_empty_branch(id, BranchName::Below) {
                String::new()
            } else {
                format!(
                    "[{}]",
                    branch_to_latex(tree, id, BranchName::Below, options)
                )
            };
            format!(
                "{}{below}{{{}}}{}",
                tree.atom(id).command,
                branch_to_latex(tree, id, BranchName::Above, options),
                supsub_to_latex(tree, id, options)
            )
        })
}

/// mathtools' `\overbracket[rule thickness][bracket height]{arg}`, `\underbracket`
pub(super) fn bracket() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let body = arg(&o, 2);
            p.tree.new_atom(AtomOptions {
                type_: Some(AtomType::Mord),
                body: Some(body),
                limits: Some(Limits::OverUnder),
                ..atom_options(&o)
            })
        })
        .serialize(|tree, id, options| with_options(tree, id, options, "math"))
}
