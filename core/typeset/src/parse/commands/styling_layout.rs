//! The second half of ui/kernel/src/kernel/latex-commands/styling.ts (registered from styling.rs, in order):
//! \mbox and \text, classes and links, sized delimiters, spacing, \mathchoice, atom classes, \operatorname,
//! \char, \rule, lines, stacking, phantoms, \not and \ne, overlaps, raised boxes and macro arguments.

use super::functions::{arg, arg_str, atom_arg, atom_options, base, plain_atom};
use super::styling::{box_data, boxed};
use crate::parse::atom::{AtomId, AtomOptions, BoxData, Tree};
use crate::parse::atoms::{
    new_macro_argument, new_overlap, new_overunder, new_phantom, new_sized_delim, new_spacing,
    OverunderOptions, PhantomFlags,
};
use crate::parse::delimiters::atoms_box_type;
use crate::parse::js::to_number;
use crate::parse::registers::{multiply_latex_value, serialize_latex_value};
use crate::parse::registry::{CreateAtomOptions, Function, Registry};
use crate::parse::serialize::{
    body_to_latex, branch_to_latex, serialize_atoms, supsub_to_latex, ToLatexOptions,
};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{
    Argument, AtomType, BranchName, Dimension, LatexValue, Limits, NumberBase, ParseMode, ValueKind,
};

/// The negation slash of \not and \ne.
const NOT_SLASH: &str = "\u{e020}";

fn zero() -> LatexValue {
    LatexValue::dimension(Dimension::new(0.0, None))
}

fn value(o: &CreateAtomOptions, i: usize) -> Option<LatexValue> {
    o.arg(i).and_then(Argument::as_value).cloned()
}

/// `command{name}{body}`, or the body alone without a name or when styles are skipped.
fn serialize_named(
    command: Option<&'static str>,
) -> impl Fn(&Tree, AtomId, &ToLatexOptions) -> String + Send + Sync + 'static {
    move |tree, id, options| {
        let body = body_to_latex(tree, id, options);
        match atom_arg(tree, id, 0).and_then(Argument::as_str) {
            Some(n) if !n.is_empty() && !options.skip_styles => {
                let c = command.unwrap_or(&tree.atom(id).command);
                format!("{c}{{{n}}}{{{body}}}")
            }
            _ => body,
        }
    }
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

fn phantom(flags: PhantomFlags) -> Function {
    Function::new().create_atom(move |p, o| {
        let body = arg(&o, 0);
        new_phantom(&mut p.tree, base(&o), body, flags)
    })
}

fn overlap(align: &'static str) -> Function {
    Function::new().create_atom(move |p, o| {
        let body = arg(&o, 0);
        new_overlap(&mut p.tree, base(&o), Ok(body), Some(align.into()), None)
    })
}

/// The size and class of the sized delimiters.
fn delimiter_size(command: &str) -> (&'static str, u8) {
    match command {
        "\\bigl" => ("mopen", 1),
        "\\Bigl" => ("mopen", 2),
        "\\biggl" => ("mopen", 3),
        "\\Biggl" => ("mopen", 4),
        "\\bigr" => ("mclose", 1),
        "\\Bigr" => ("mclose", 2),
        "\\biggr" => ("mclose", 3),
        "\\Biggr" => ("mclose", 4),
        "\\bigm" => ("mrel", 1),
        "\\Bigm" => ("mrel", 2),
        "\\biggm" => ("mrel", 3),
        "\\Biggm" => ("mrel", 4),
        "\\big" => ("mord", 1),
        "\\Big" => ("mord", 2),
        "\\bigg" => ("mord", 3),
        _ => ("mord", 4),
    }
}

/// A raised box: `offset` from the value argument.
fn raised(offset: fn(Option<&LatexValue>) -> Option<LatexValue>) -> Function {
    Function::new().create_atom(move |p, o| {
        let body = arg(&o, 1);
        let d = BoxData {
            padding: Some(zero()),
            offset: Some(offset(o.arg(0).and_then(Argument::as_value)).unwrap_or_else(zero)),
            ..Default::default()
        };
        boxed(p, &o, body, d)
    })
}

fn serialize_raised(
    command: &'static str,
    offset: fn(Option<&LatexValue>) -> Option<String>,
) -> impl Fn(&Tree, AtomId, &ToLatexOptions) -> String + Send + Sync + 'static {
    move |tree, id, options| {
        let d = box_data(tree, id);
        latex_command(
            command,
            &[
                &offset(d.offset.as_ref()).unwrap_or_else(|| "0pt".into()),
                &body_to_latex(tree, id, options),
            ],
        )
    }
}

/// Register the definitions of the second half of styling.ts.
pub fn register(r: &mut Registry) {
    // a rough synonym of \text: the font of the running text, not the math font
    r.define_function(
        &["mbox"],
        "{:text}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let body = arg(&o, 0);
                p.tree.new_atom(AtomOptions {
                    type_: Some(AtomType::Mord),
                    body: Some(body),
                    mode: Some(ParseMode::Math),
                    ..atom_options(&o)
                })
            })
            .serialize(|tree, id, options| {
                latex_command(
                    "\\mbox",
                    &[&body_to_latex(tree, id, &options.with_mode("text"))],
                )
            }),
    );

    r.define_function(
        &["text"],
        "{:text}",
        Function::new()
            .if_mode(ParseMode::Math)
            .apply_mode(ParseMode::Text),
    );

    // a class (MathJax \class, KaTeX \htmlClass), an id (\cssId, \htmlId), data (\htmlData), CSS (\style,
    // \htmlStyle), a link
    let named = || {
        Function::new().create_atom(|p, o| {
            let body = arg(&o, 1);
            plain_atom(p, &o, Some(AtomType::Mord), Some(body))
        })
    };
    r.define_function(
        &["class", "htmlClass"],
        "{name:string}{content:auto*}",
        named().serialize(serialize_named(None)),
    );
    r.define_function(
        &["cssId", "htmlId"],
        "{id:string}{content:auto*}",
        named().serialize(serialize_named(None)),
    );
    r.define_function(
        &["htmlData"],
        "{data:string}{content:auto*}",
        named().serialize(serialize_named(Some("\\htmlData"))),
    );
    r.define_function(
        &["style", "htmlStyle"],
        "{data:string}{content:auto*}",
        named().serialize(serialize_named(None)),
    );
    r.define_function(&["href"], "{url:string}{content:auto*}", named());

    // \em and \emph, in text and math mode
    r.define_function(
        &["em"],
        "{:rest}",
        Function::new()
            .create_atom(|p, o| {
                let body = arg(&o, 0);
                plain_atom(p, &o, None, Some(body))
            })
            .serialize(|tree, id, options| {
                let body = body_to_latex(tree, id, options);
                if options.skip_styles {
                    body
                } else {
                    format!("{{\\em {body}}}")
                }
            }),
    );
    r.define_function(
        &["emph"],
        "{:auto}",
        Function::new()
            .create_atom(|p, o| {
                // (the original takes the second argument, which is never there)
                let body = arg(&o, 1);
                plain_atom(p, &o, None, Some(body))
            })
            .serialize(|tree, id, options| {
                let body = body_to_latex(tree, id, options);
                if options.skip_styles {
                    body
                } else {
                    format!("\\emph{{{body}}}")
                }
            }),
    );

    r.define_function(
        &[
            "bigl", "Bigl", "biggl", "Biggl", "bigr", "Bigr", "biggr", "Biggr", "bigm", "Bigm",
            "biggm", "Biggm", "big", "Big", "bigg", "Bigg",
        ],
        "{:delim}",
        Function::new()
            .create_atom(|p, o| {
                let (class, size) = delimiter_size(&o.command);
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
            }),
    );

    // \hspace (and \hspace*, the same without line breaking); \kern, \mkern, \mskip, \hskip and \mspace, in any
    // units, braced or not
    let spacing = || {
        Function::new().create_atom(|p, o| {
            let width = value(&o, 0).unwrap_or_else(zero);
            new_spacing(&mut p.tree, base(&o), Some(width), false)
        })
    };
    r.define_function(&["hspace", "hspace*"], "{width:value}", spacing());
    r.define_function(
        &["mkern", "kern", "mskip", "hskip", "mspace"],
        "{width:value}",
        spacing(),
    );

    // display, text, script and scriptscript
    r.define_function(
        &["mathchoice"],
        "{:math}{:math}{:math}{:math}",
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
            }),
    );

    r.define_function(
        &["mathop"],
        "{:auto}",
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
            .serialize(serialize_operator),
    );

    r.define_function(
        &[
            "mathbin",
            "mathrel",
            "mathopen",
            "mathclose",
            "mathpunct",
            "mathord",
            "mathinner",
        ],
        "{:auto}",
        Function::new().create_atom(|p, o| {
            let type_ = match o.command.as_str() {
                "\\mathbin" => AtomType::Mbin,
                "\\mathrel" => AtomType::Mrel,
                "\\mathopen" => AtomType::Mopen,
                "\\mathclose" => AtomType::Mclose,
                "\\mathpunct" => AtomType::Mpunct,
                "\\mathord" => AtomType::Mord,
                _ => AtomType::Minner,
            };
            let body = arg(&o, 0);
            plain_atom(p, &o, Some(type_), Some(body))
        }),
    );

    // amsmath's \operatorname sets ":.'-/*" as in text mode (not the space), upright unless styled
    r.define_function(
        &["operatorname", "operatorname*"],
        "{operator:math}",
        Function::new()
            .create_atom(|p, o| {
                let body = arg(&o, 0);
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
                let limits = if o.command == "\\operatorname" {
                    Limits::Adjacent
                } else {
                    Limits::OverUnder
                };
                p.tree.new_atom(AtomOptions {
                    type_: Some(AtomType::Mop),
                    body: Some(body),
                    is_function: true,
                    limits: Some(limits),
                    ..atom_options(&o)
                })
            })
            .serialize(serialize_operator),
    );

    // a MathJax extension
    r.define_function(
        &["char", "unicode"],
        "{charcode:value}",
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
            }),
    );

    // a box of a width and height
    r.define_function(
        &["rule"],
        "[raise:value]{width:value}{thickness:value}",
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
            }),
    );

    r.define_function(
        &["overline", "underline"],
        "{:auto}",
        Function::new().create_atom(|p, o| {
            let body = arg(&o, 0);
            plain_atom(p, &o, None, Some(body))
        }),
    );

    r.define_function(
        &["overset"],
        "{:auto}{base:auto}",
        Function::new()
            .create_atom(|p, o| {
                let body = arg(&o, 1);
                let box_type = atoms_box_type(&p.tree, &body).to_string();
                new_overunder(
                    &mut p.tree,
                    OverunderOptions {
                        above: Some(arg(&o, 0)),
                        body: Some(body),
                        box_type: Some(box_type),
                        ..overunder(&o)
                    },
                )
            })
            .serialize(serialize_stack(BranchName::Above)),
    );

    r.define_function(
        &["underset"],
        "{:auto}{base:auto}",
        Function::new()
            .create_atom(|p, o| {
                let body = arg(&o, 1);
                let box_type = atoms_box_type(&p.tree, &body).to_string();
                new_overunder(
                    &mut p.tree,
                    OverunderOptions {
                        below: Some(arg(&o, 0)),
                        body: Some(body),
                        box_type: Some(box_type),
                        ..overunder(&o)
                    },
                )
            })
            .serialize(serialize_stack(BranchName::Below)),
    );

    r.define_function(
        &["overunderset"],
        "{above:auto}{below:auto}{base:auto}",
        Function::new()
            .create_atom(|p, o| {
                let body = arg(&o, 2);
                let box_type = atoms_box_type(&p.tree, &body).to_string();
                new_overunder(
                    &mut p.tree,
                    OverunderOptions {
                        above: Some(arg(&o, 0)),
                        below: Some(arg(&o, 1)),
                        body: Some(body),
                        box_type: Some(box_type),
                        ..overunder(&o)
                    },
                )
            })
            .serialize(serialize_stack(BranchName::Below)),
    );

    // \stackrel and \stackbin give the class of the result; obsolete, \overset and \underset find it
    r.define_function(
        &["stackrel", "stackbin"],
        "[below:auto]{above:auto}{base:auto}",
        Function::new()
            .create_atom(|p, o| {
                let box_type = if o.command == "\\stackrel" {
                    "rel"
                } else {
                    "bin"
                };
                new_overunder(
                    &mut p.tree,
                    OverunderOptions {
                        body: Some(arg(&o, 2)),
                        above: Some(arg(&o, 1)),
                        below: Some(arg(&o, 0)),
                        box_type: Some(box_type.into()),
                        ..overunder(&o)
                    },
                )
            })
            .serialize(serialize_stack(BranchName::Above)),
    );

    r.define_function(
        &["smash"],
        "[:string]{:auto}",
        Function::new().create_atom(|p, o| {
            let which = arg_str(&o, 0);
            let flags = PhantomFlags {
                smash_height: which.is_none_or(|s| s.contains('t')),
                smash_depth: which.is_none_or(|s| s.contains('b')),
                ..Default::default()
            };
            let body = arg(&o, 1);
            new_phantom(&mut p.tree, base(&o), body, flags)
        }),
    );
    r.define_function(
        &["vphantom"],
        "{:auto}",
        phantom(PhantomFlags {
            is_invisible: true,
            smash_width: true,
            ..Default::default()
        }),
    );
    r.define_function(
        &["hphantom"],
        "{:auto}",
        phantom(PhantomFlags {
            is_invisible: true,
            smash_height: true,
            smash_depth: true,
            ..Default::default()
        }),
    );
    r.define_function(
        &["phantom"],
        "{:auto}",
        phantom(PhantomFlags {
            is_invisible: true,
            ..Default::default()
        }),
    );
    r.define_function(
        &["mathstrut"],
        "",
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
        }),
    );

    r.define_function(
        &["not"],
        "{:math}",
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
            }),
    );

    r.define_function(
        &["ne", "neq"],
        "",
        Function::new()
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
            .serialize(|tree, id, _| tree.atom(id).command.clone()),
    );

    // latex.ltx \rlap, \llap, \clap; mathtools \mathrlap, \mathllap, \mathclap
    r.define_function(&["rlap"], "{:auto}", overlap("right"));
    r.define_function(&["llap"], "{:auto}", overlap("left"));
    r.define_function(&["mathrlap"], "{:math}", overlap("right"));
    r.define_function(&["mathllap"], "{:math}", overlap("left"));
    r.define_function(&["clap"], "{:auto}", overlap("center"));
    r.define_function(&["mathclap"], "{:math}", overlap("center"));

    r.define_function(
        &["raisebox"],
        "{:value}{:text}",
        raised(|v| v.cloned()).serialize(serialize_raised("\\raisebox", serialize_latex_value)),
    );
    r.define_function(
        &["raise"],
        "{:value}{:auto}",
        raised(|v| v.cloned()).serialize(serialize_raised("\\raise", serialize_latex_value)),
    );
    r.define_function(
        &["lower"],
        "{:value}{:auto}",
        raised(|v| multiply_latex_value(v, -1.0)).serialize(serialize_raised("\\lower", |v| {
            let zero = zero();
            serialize_latex_value(multiply_latex_value(Some(v.unwrap_or(&zero)), -1.0).as_ref())
        })),
    );

    // a macro's argument inside its expansion, kept as a slot (the parser writes it when it expands a macro);
    // written as its body
    r.define_function(
        &["kernelmacroarg"],
        "{index:string}{body:auto}",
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
        }),
    );
}
