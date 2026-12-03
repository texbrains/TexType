//! Boxes, spaces, phantoms, overlaps, raised boxes, annotations, rules, character codes, registers and macro
//! slots. Ported from ui/kernel/src/kernel/latex-commands/styling.ts, symbols.ts and kernel-commands.ts.

use super::{arg, arg_str, atom_arg, atom_options, base, plain_atom};
use crate::parse::atom::{AtomId, AtomKind, AtomOptions, BoxData, Tree};
use crate::parse::atoms::{
    new_box, new_macro_argument, new_overlap, new_phantom, new_spacing, PhantomFlags,
};
use crate::parse::js::to_number;
use crate::parse::parser::Parser;
use crate::parse::registers::{multiply_latex_value, serialize_latex_value};
use crate::parse::registry::{CreateAtomOptions, Function};
use crate::parse::serialize::{body_to_latex, serialize_atoms, supsub_to_latex, ToLatexOptions};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{
    Argument, AtomType, Dimension, LatexValue, NumberBase, ParseMode, ValueKind,
};

fn zero() -> LatexValue {
    LatexValue::dimension(Dimension::new(0.0, None))
}

/// A space whose width the command gives (`\quad`, `\,`).
pub(super) fn space() -> Function {
    Function::new().create_atom(|p, o| new_spacing(&mut p.tree, base(&o), None, false))
}

/// A space of the argument's width: \hspace, \kern, \mkern, \mskip, \hskip and \mspace, in any units, braced or
/// not.
pub(super) fn space_value() -> Function {
    Function::new().create_atom(|p, o| {
        let width = o
            .arg(0)
            .and_then(Argument::as_value)
            .cloned()
            .unwrap_or_else(zero);
        new_spacing(&mut p.tree, base(&o), Some(width), false)
    })
}

/// amsmath's \leftroot{n} and \uproot{n}, inside the index of \sqrt[...]{...}.
pub(super) fn root_space() -> Function {
    space().serialize(|tree, id, _| {
        let a = tree.atom(id);
        let value = atom_arg(tree, id, 0).and_then(Argument::as_value);
        let text = serialize_latex_value(value).unwrap_or_else(|| "0".into());
        format!("{}{{{text}}}", a.command)
    })
}

/// The box data of a box atom.
fn box_data(tree: &Tree, id: AtomId) -> BoxData {
    match &tree.atom(id).kind {
        AtomKind::Box(b) => (**b).clone(),
        _ => BoxData::default(),
    }
}

/// `new BoxAtom({ ...options, body, ... })`
fn boxed(p: &mut Parser, o: &CreateAtomOptions, body: Vec<AtomId>, d: BoxData) -> AtomId {
    new_box(
        &mut p.tree,
        Some(o.mode),
        Some(o.command.clone()),
        Some(o.style.clone()),
        body,
        d,
    )
}

/// amsmath's `\boxed{x}`
pub(super) fn boxed_math() -> Function {
    Function::new().create_atom(|p, o| {
        let body = arg(&o, 0);
        let d = BoxData {
            framecolor: Some(LatexValue::string("black")),
            ..Default::default()
        };
        boxed(p, &o, body, d)
    })
}

/// `\fcolorbox{frame}{background}{text}`
pub(super) fn frame_color_box() -> Function {
    Function::new()
        .apply_mode(ParseMode::Text)
        .create_atom(|p, o| {
            let value = |i: usize, default: &str| {
                Some(
                    o.arg(i)
                        .and_then(Argument::as_value)
                        .cloned()
                        .unwrap_or_else(|| LatexValue::string(default)),
                )
            };
            let d = BoxData {
                framecolor: value(0, "blue"),
                backgroundcolor: value(1, "yellow"),
                ..Default::default()
            };
            let body = arg(&o, 2);
            boxed(p, &o, body, d)
        })
        .serialize(|tree, id, options| {
            let body = body_to_latex(tree, id, &options.with_mode("text"));
            if options.skip_styles {
                return body;
            }
            let d = box_data(tree, id);
            latex_command(
                &tree.atom(id).command,
                &[
                    &serialize_latex_value(d.framecolor.as_ref()).unwrap_or_default(),
                    &serialize_latex_value(d.backgroundcolor.as_ref()).unwrap_or_default(),
                    &body,
                ],
            )
        })
}

/// MathJax's `\bbox[background, padding, border:style]{body}`
pub(super) fn bbox() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let body = arg(&o, 1);
            let d = match o.arg(0) {
                Some(Argument::BBox(b)) => BoxData {
                    padding: b.padding.clone(),
                    border: b.border.clone(),
                    backgroundcolor: b.backgroundcolor.clone(),
                    ..Default::default()
                },
                _ => BoxData::default(),
            };
            boxed(p, &o, body, d)
        })
        .serialize(|tree, id, options: &ToLatexOptions| {
            if options.skip_styles {
                return body_to_latex(tree, id, options);
            }
            let d = box_data(tree, id);
            let mut result = tree.atom(id).command.clone();
            // (the original tests Number.isFinite(padding), false for a value)
            if d.border.is_some() || d.backgroundcolor.is_some() {
                let mut parameters: Vec<String> = Vec::new();
                if d.padding.is_some() {
                    parameters.push(serialize_latex_value(d.padding.as_ref()).unwrap_or_default());
                }
                if let Some(b) = d.border.as_ref().filter(|b| !b.is_empty()) {
                    parameters.push(format!("border: {b}"));
                }
                if d.backgroundcolor.is_some() {
                    parameters.push(
                        serialize_latex_value(d.backgroundcolor.as_ref()).unwrap_or_default(),
                    );
                }
                result += &format!("[{}]", parameters.join(","));
            }
            latex_command(&result, &[&body_to_latex(tree, id, options)])
        })
}

/// `\cmd[a][b]{body}` and the scripts the atom carries (optional arguments kept as written).
pub(super) fn with_options(
    tree: &Tree,
    id: AtomId,
    options: &ToLatexOptions,
    default_mode: &str,
) -> String {
    let a = tree.atom(id);
    let mut result = a.command.clone();
    for i in 0..2 {
        let opt = match atom_arg(tree, id, i) {
            None => None,
            Some(Argument::String(s)) => Some(s.clone()),
            Some(Argument::Value(v)) => Some(serialize_latex_value(Some(v)).unwrap_or_default()),
            Some(_) => Some(String::new()),
        };
        if let Some(opt) = opt {
            result += &format!("[{opt}]");
        }
    }
    join_latex(&[
        latex_command(
            &result,
            &[&body_to_latex(tree, id, &options.with_mode(default_mode))],
        ),
        supsub_to_latex(tree, id, options),
    ])
}

/// A text argument in an hbox (\mbox, \fbox, \hbox): a mord in math mode; with `options`, `[width][position]`
/// first (\framebox).
pub(super) fn text_box(options: bool) -> Function {
    let body_arg = if options { 2 } else { 0 };
    Function::new()
        .create_atom(move |p, o| {
            let body = arg(&o, body_arg);
            p.tree.new_atom(AtomOptions {
                type_: Some(AtomType::Mord),
                body: Some(body),
                mode: Some(ParseMode::Math),
                ..atom_options(&o)
            })
        })
        .serialize(move |tree, id, o| {
            if options {
                return with_options(tree, id, o, "text");
            }
            latex_command(
                &tree.atom(id).command,
                &[&body_to_latex(tree, id, &o.with_mode("text"))],
            )
        })
}

/// A class, id, data, CSS or link for the argument; `written`: written back as `\cmd{name}{body}`, else (and
/// without a name, or when styles are skipped) as the body.
pub(super) fn annotation(written: bool) -> Function {
    let f = Function::new().create_atom(|p, o| {
        let body = arg(&o, 1);
        plain_atom(p, &o, Some(AtomType::Mord), Some(body))
    });
    if !written {
        return f;
    }
    f.serialize(|tree, id, options| {
        let body = body_to_latex(tree, id, options);
        match atom_arg(tree, id, 0).and_then(Argument::as_str) {
            Some(n) if !n.is_empty() && !options.skip_styles => {
                format!("{}{{{n}}}{{{body}}}", tree.atom(id).command)
            }
            _ => body,
        }
    })
}

/// display, text, script and scriptscript
pub(super) fn math_choice() -> Function {
    Function::new()
        .create_atom(|p, o| plain_atom(p, &o, None, None))
        .serialize(|tree, id, options| {
            let part = |i: usize| match atom_arg(tree, id, i) {
                Some(Argument::Atoms(a)) => serialize_atoms(tree, a, options),
                // (the original reads a group as a list of atoms: no LaTeX)
                _ => String::new(),
            };
            format!(
                "\\mathchoice{{{}}}{{{}}}{{{}}}{{{}}}",
                part(0),
                part(1),
                part(2),
                part(3)
            )
        })
}

/// A character by its code (MathJax's \unicode).
pub(super) fn char_code() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let type_ = if o.mode == ParseMode::Text {
                AtomType::Text
            } else {
                AtomType::Mord
            };
            plain_atom(p, &o, Some(type_), None)
        })
        .serialize(|tree, id, _| {
            let fallback = LatexValue::new(ValueKind::Number {
                number: 0x2753 as f64,
                base: Some(NumberBase::Hexadecimal),
            });
            let v = atom_arg(tree, id, 0)
                .and_then(Argument::as_value)
                .unwrap_or(&fallback);
            format!(
                "{}{}",
                tree.atom(id).command,
                serialize_latex_value(Some(v)).unwrap_or_else(|| "null".into())
            )
        })
}

/// A box of a width and height.
pub(super) fn rule() -> Function {
    Function::new()
        .create_atom(|p, o| plain_atom(p, &o, None, None))
        .serialize(|tree, id, _| {
            let v = |i: usize| {
                serialize_latex_value(atom_arg(tree, id, i).and_then(Argument::as_value))
                    .unwrap_or_else(|| "null".into())
            };
            let raise = if atom_arg(tree, id, 0).is_some() {
                format!("[{}]", v(0))
            } else {
                String::new()
            };
            format!("\\rule{raise}{{{}}}{{{}}}", v(1), v(2))
        })
}

/// An invisible argument; its width, height or depth smashed.
pub(super) fn phantom(width: bool, height: bool, depth: bool) -> Function {
    let flags = PhantomFlags {
        is_invisible: true,
        smash_width: width,
        smash_height: height,
        smash_depth: depth,
    };
    Function::new().create_atom(move |p, o| {
        let body = arg(&o, 0);
        new_phantom(&mut p.tree, base(&o), body, flags)
    })
}

/// `\smash[t|b]{x}`
pub(super) fn smash() -> Function {
    Function::new().create_atom(|p, o| {
        let which = arg_str(&o, 0);
        let flags = PhantomFlags {
            smash_height: which.is_none_or(|s| s.contains('t')),
            smash_depth: which.is_none_or(|s| s.contains('b')),
            ..Default::default()
        };
        let body = arg(&o, 1);
        new_phantom(&mut p.tree, base(&o), body, flags)
    })
}

/// `\mathstrut`: an invisible parenthesis.
pub(super) fn strut() -> Function {
    Function::new().create_atom(|p, o| {
        let paren = p.tree.new_atom(AtomOptions {
            value: Some("(".into()),
            ..Default::default()
        });
        let flags = PhantomFlags {
            is_invisible: true,
            ..Default::default()
        };
        new_phantom(&mut p.tree, base(&o), vec![paren], flags)
    })
}

/// latex.ltx \rlap, \llap; mathtools \clap, \mathrlap, \mathllap, \mathclap
pub(super) fn lap(align: &'static str) -> Function {
    Function::new().create_atom(move |p, o| {
        let body = arg(&o, 0);
        new_overlap(&mut p.tree, base(&o), Ok(body), Some(align.into()), None)
    })
}

/// A raised box, lowered when `lower`: the offset from the value argument; written `\name{offset}{body}`.
pub(super) fn raise(name: &'static str, lower: bool) -> Function {
    let offset = move |v: Option<&LatexValue>| {
        if lower {
            multiply_latex_value(v, -1.0)
        } else {
            v.cloned()
        }
    };
    Function::new()
        .create_atom(move |p, o| {
            let body = arg(&o, 1);
            let d = BoxData {
                padding: Some(zero()),
                offset: Some(offset(o.arg(0).and_then(Argument::as_value)).unwrap_or_else(zero)),
                ..Default::default()
            };
            boxed(p, &o, body, d)
        })
        .serialize(move |tree, id, options| {
            let d = box_data(tree, id);
            let written = if lower {
                let zero = zero();
                serialize_latex_value(
                    multiply_latex_value(Some(d.offset.as_ref().unwrap_or(&zero)), -1.0).as_ref(),
                )
            } else {
                serialize_latex_value(d.offset.as_ref())
            };
            latex_command(
                &format!("\\{name}"),
                &[
                    &written.unwrap_or_else(|| "0pt".into()),
                    &body_to_latex(tree, id, options),
                ],
            )
        })
}

/// A macro's argument inside its expansion, kept as a slot (the parser writes it when it expands a macro);
/// written as its body.
pub(super) fn slot() -> Function {
    Function::new().create_atom(|p, o| {
        let index = arg_str(&o, 0).map_or(0.0, to_number);
        let index = if index.is_nan() { 0.0 } else { index };
        let body = arg(&o, 1);
        new_macro_argument(
            &mut p.tree,
            index,
            body,
            Some(o.mode),
            Some(o.style.clone()),
        )
    })
}

/// `\the<register>`
pub(super) fn register() -> Function {
    Function::new()
        .create_atom(|p, o| {
            p.tree.new_atom(AtomOptions {
                capture_selection: Some(true),
                ..atom_options(&o)
            })
        })
        .serialize(|tree, id, _| {
            let value = atom_arg(tree, id, 0).and_then(Argument::as_value);
            format!(
                "\\the{}",
                serialize_latex_value(value).unwrap_or_else(|| "\\relax".into())
            )
        })
}
