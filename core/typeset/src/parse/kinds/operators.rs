//! Operators, big operators, atom classes, roots, sized delimiters and the negation slash. Ported from
//! ui/kernel/src/kernel/latex-commands/functions.ts and styling.ts.

use super::{arg, arg_str, atom_arg, atom_options, base, name, plain_atom};
use crate::commands::Class;
use crate::parse::atom::{arg_atoms, AtomId, AtomOptions, Tree};
use crate::parse::atoms::{
    new_extensible_symbol, new_middle_delim, new_operator, new_overlap, new_sized_delim, new_surd,
};
use crate::parse::registry::Function;
use crate::parse::serialize::{body_to_latex, serialize_atoms, supsub_to_latex, ToLatexOptions};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{Argument, AtomType, Limits};

/// The negation slash of \not and \ne.
const NOT_SLASH: &str = "\u{e020}";

/// `new OperatorAtom(text, { ...options, limits, isFunction, variant, variantStyle })`; no text: the name.
pub(super) fn operator(
    text: Option<&'static str>,
    limits: Limits,
    function: bool,
    variant: &'static str,
    upright: bool,
) -> Function {
    Function::new().create_atom(move |p, o| {
        let s = text.unwrap_or_else(|| name(&o.command)).to_string();
        new_operator(
            &mut p.tree,
            &s,
            base(&o),
            function,
            Some(variant.into()),
            upright.then(|| "up".to_string()),
            Some(limits),
        )
    })
}

/// A symbol that grows in display style, centered on the axis.
pub(super) fn big_operator(char: char, limits: Limits, variant: Option<&'static str>) -> Function {
    Function::new().create_atom(move |p, o| {
        new_extensible_symbol(
            &mut p.tree,
            &char.to_string(),
            base(&o),
            false,
            variant.map(str::to_string),
            Some(limits),
        )
    })
}

/// The command, the body, the limits written explicitly and the scripts (\mathop, \operatorname).
fn serialize_operator(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let a = tree.atom(id);
    let mut result = vec![latex_command(
        &a.command,
        &[&body_to_latex(tree, id, options)],
    )];
    if a.explicit_subsup_placement {
        match a.subsup_placement {
            Some(Limits::OverUnder) => result.push("\\limits".into()),
            Some(Limits::Adjacent) => result.push("\\nolimits".into()),
            Some(Limits::Auto) => result.push("\\displaylimits".into()),
            None => {}
        }
    }
    result.push(supsub_to_latex(tree, id, options));
    join_latex(&result)
}

pub(super) fn math_operator() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let body = arg(&o, 0);
            p.tree.new_atom(AtomOptions {
                type_: Some(AtomType::Mop),
                body: Some(body),
                limits: Some(Limits::OverUnder),
                is_function: true,
                capture_selection: Some(true),
                ..atom_options(&o)
            })
        })
        .serialize(serialize_operator)
}

/// amsmath's \operatorname sets ":.'-/*" as in text mode (not the space), upright unless styled.
pub(super) fn operator_name(limits: Limits) -> Function {
    Function::new()
        .create_atom(move |p, o| {
            let body = p.inline_bodies(arg(&o, 0));
            for &x in &body {
                let a = p.tree.atom_mut(x);
                if a.type_ == Some(AtomType::First) {
                    continue;
                }
                a.type_ = Some(AtomType::Mord);
                a.value = match a.value.as_deref() {
                    Some("\u{2217}") => Some("*".into()),
                    Some("\u{2212}") => Some("-".into()),
                    _ => a.value.take(),
                };
                a.is_function = false;
                if !a.style.truthy("variant") && !a.style.truthy("variantStyle") {
                    a.style.set_str("variant", "main");
                    a.style.set_str("variantStyle", "up");
                }
            }
            p.tree.new_atom(AtomOptions {
                type_: Some(AtomType::Mop),
                body: Some(body),
                is_function: true,
                limits: Some(limits),
                ..atom_options(&o)
            })
        })
        .serialize(serialize_operator)
}

pub(super) fn math_class(type_: AtomType) -> Function {
    Function::new().create_atom(move |p, o| {
        let body = arg(&o, 0);
        plain_atom(p, &o, Some(type_), Some(body))
    })
}

pub(super) fn radical() -> Function {
    Function::new().create_atom(|p, o| {
        let body = arg(&o, 1);
        let index = o.arg(0).map(|a| arg_atoms(Some(a)));
        new_surd(&mut p.tree, base(&o), body, index)
    })
}

pub(super) fn middle() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let delim = arg_str(&o, 0).unwrap_or("|").to_string();
            new_middle_delim(&mut p.tree, base(&o), &delim, 1)
        })
        // the delimiter as a token (\middle\vert, \middle|), never braced: TeX wants a delimiter
        .serialize(|tree, id, _| {
            let a = tree.atom(id);
            join_latex(&[a.command.as_str(), a.value.as_deref().unwrap_or("")])
        })
}

pub(super) fn sized_delimiter(class: Class, size: u8) -> Function {
    let class = match class {
        Class::Open => "mopen",
        Class::Close => "mclose",
        Class::Rel => "mrel",
        _ => "mord",
    };
    Function::new()
        .create_atom(move |p, o| {
            let delim = arg_str(&o, 0).unwrap_or(".").to_string();
            new_sized_delim(&mut p.tree, base(&o), &delim, class, size)
        })
        // as LaTeX reads it: \bigl{x}, not \biglx
        .serialize(|tree, id, _| {
            let a = tree.atom(id);
            let v = a.value.clone().unwrap_or_default();
            let v = if v.starts_with(|c: char| c.is_ascii_alphabetic()) {
                format!("{{{v}}}")
            } else {
                v
            };
            join_latex(&[a.command.clone(), v])
        })
}

/// `\not` over its argument (alone: the slash as a relation), or `\ne`: the slash over `=`.
pub(super) fn negation(equals: bool) -> Function {
    if equals {
        return Function::new()
            .create_atom(|p, o| {
                let slash = new_overlap(
                    &mut p.tree,
                    base(&o),
                    Err(NOT_SLASH.into()),
                    Some("right".into()),
                    Some("rel".into()),
                );
                let equals = p.tree.new_atom(AtomOptions {
                    value: Some("=".into()),
                    ..atom_options(&o)
                });
                p.tree.new_atom(AtomOptions {
                    type_: Some(AtomType::Mrel),
                    body: Some(vec![slash, equals]),
                    capture_selection: Some(true),
                    ..atom_options(&o)
                })
            })
            .serialize(|tree, id, _| tree.atom(id).command.clone());
    }
    Function::new()
        .create_atom(|p, o| {
            let body = arg(&o, 0);
            if body.is_empty() {
                return p.tree.new_atom(AtomOptions {
                    type_: Some(AtomType::Mrel),
                    value: Some(NOT_SLASH.into()),
                    ..atom_options(&o)
                });
            }
            let slash = new_overlap(
                &mut p.tree,
                base(&o),
                Err(NOT_SLASH.into()),
                Some("right".into()),
                None,
            );
            p.tree.new_atom(AtomOptions {
                body: Some(std::iter::once(slash).chain(body).collect()),
                capture_selection: Some(true),
                ..atom_options(&o)
            })
        })
        .serialize(|tree, id, options| {
            let arg = atom_arg(tree, id, 0);
            let group = match arg {
                Some(Argument::Group(g)) => Some(g),
                _ => None,
            };
            if tree.atom(id).value.as_deref() != Some(NOT_SLASH) {
                return match (group, arg) {
                    (Some(g), _) => format!("\\not{{{}}}", serialize_atoms(tree, g, options)),
                    (None, Some(Argument::Atoms(a))) => {
                        format!("\\not{}", serialize_atoms(tree, a, options))
                    }
                    _ => "\\not".into(),
                };
            }
            if group.is_some() {
                "\\not{}".into()
            } else {
                "\\not".into()
            }
        })
}
