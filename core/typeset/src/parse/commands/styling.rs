//! Tooltips, colors, boxes, sizes and fonts. Ported from ui/kernel/src/kernel/latex-commands/styling.ts, whose
//! second half (\mbox onwards: classes, delimiters, spacing, stacking, phantoms, overlaps, raised boxes) is in
//! styling_layout.rs.

use super::functions::{arg, base, plain_atom};
use crate::parse::atom::{AtomId, AtomKind, BoxData, Tree};
use crate::parse::atoms::{new_box, new_tooltip};
use crate::parse::registers::serialize_latex_value;
use crate::parse::registry::{CreateAtomOptions, Function, Registry};
use crate::parse::serialize::{body_to_latex, serialize_atoms, ToLatexOptions};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{Argument, LatexValue, ParseMode, SVal, Style};

/// The value argument `i` of applyStyle's arguments.
fn value_arg(args: &[Option<Argument>], i: usize) -> Option<&LatexValue> {
    args.get(i)
        .and_then(Option::as_ref)
        .and_then(Argument::as_value)
}

fn str_or_undefined(s: Option<String>) -> SVal {
    s.map_or(SVal::Undefined, SVal::Str)
}

/// A color of toColor: `null` when the value is not a string.
fn str_or_null(s: Option<String>) -> SVal {
    s.map_or(SVal::Null, SVal::Str)
}

/// `{ ...style, key: value }` for each pair.
fn styled(pairs: &'static [(&'static str, &'static str)]) -> Function {
    Function::new().apply_style(move |style, _, _, _| {
        let mut s = style.clone();
        for (k, v) in pairs {
            s.set_str(k, v);
        }
        s
    })
}

/// A command that sets a style for the argument read after it, in a mode.
fn styled_in(mode: ParseMode, pairs: &'static [(&'static str, &'static str)]) -> Function {
    styled(pairs).apply_mode(mode)
}

fn tooltip(content: ParseMode) -> Function {
    Function::new()
        .create_atom(move |p, o| {
            let body = arg(&o, 0);
            let tip = arg(&o, 1);
            new_tooltip(&mut p.tree, base(&o), content, Some(body), Some(tip))
        })
        .serialize(move |tree, id, options| {
            if options.skip_styles {
                return body_to_latex(tree, id, options);
            }
            let AtomKind::Tooltip { tooltip } = tree.atom(id).kind else {
                return String::new();
            };
            format!(
                "{}{{{}}}{{{}}}",
                tree.atom(id).command,
                body_to_latex(tree, id, options),
                serialize_atoms(tree, &[tooltip], &options.with_mode(content.as_str()))
            )
        })
}

/// The box data of a box atom.
pub(super) fn box_data(tree: &Tree, id: AtomId) -> BoxData {
    match &tree.atom(id).kind {
        AtomKind::Box(b) => (**b).clone(),
        _ => BoxData::default(),
    }
}

/// `new BoxAtom({ ...options, body, ... })`
pub(super) fn boxed(
    p: &mut crate::parse::parser::Parser,
    o: &CreateAtomOptions,
    body: Vec<AtomId>,
    d: BoxData,
) -> AtomId {
    new_box(
        &mut p.tree,
        Some(o.mode),
        Some(o.command.clone()),
        Some(o.style.clone()),
        body,
        d,
    )
}

/// The symbol-wide weight of \boldsymbol and \bm, resolved after the inner font selectors and resets, on the
/// argument's atoms and all their descendants.
fn apply_symbol_bold(tree: &mut Tree, atoms: Vec<AtomId>) -> Vec<AtomId> {
    let mut targets: Vec<AtomId> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for &atom in &atoms {
        for t in std::iter::once(atom).chain(tree.children(atom)) {
            if seen.insert(t) {
                targets.push(t);
            }
        }
    }
    for atom in targets {
        let a = tree.atom(atom);
        if a.mode != ParseMode::Math || a.type_ == Some(crate::parse::types::AtomType::First) {
            continue;
        }
        let variant = a.style.get("variant").and_then(SVal::as_str);
        let current = a.style.get("variantStyle").and_then(SVal::as_str);
        let next = match variant {
            // the implicit families keep their bold; an explicit italic gets the weight and keeps its slant
            None | Some("normal") | Some("main") | Some("ams") => match current {
                Some("bold") | Some("bolditalic") => continue,
                Some("italic") => "bolditalic",
                None | Some("up") => "bold",
                _ => continue,
            },
            // the other families with a bold form (MathJax BOLDVARIANT)
            Some("calligraphic") | Some("script") | Some("fraktur") | Some("sans-serif") => {
                match current {
                    None | Some("up") => "bold",
                    _ => continue,
                }
            }
            // double-struck, monospace and the others keep their style
            _ => continue,
        };
        tree.atom_mut(atom).style.set_str("variantStyle", next);
        tree.set_dirty(atom);
    }
    atoms
}

/// Register this file's definitions.
pub fn register(r: &mut Registry) {
    r.define_function(&["mathtip"], "{:auto}{:math}", tooltip(ParseMode::Math));
    r.define_function(&["texttip"], "{:auto}{:text}", tooltip(ParseMode::Text));

    r.define_function(
        &["error"],
        "{:math}",
        Function::new()
            .create_atom(|p, o| {
                let body = arg(&o, 0);
                plain_atom(p, &o, None, Some(body))
            })
            .serialize(|tree, id, options| {
                format!("\\error{{{}}}", body_to_latex(tree, id, options))
            }),
    );

    r.define_function(
        &["ensuremath"],
        "{:math}",
        Function::new()
            .create_atom(|p, o| {
                let body = arg(&o, 0);
                plain_atom(p, &o, None, Some(body))
            })
            .serialize(|tree, id, options| {
                format!(
                    "{}{{{}}}",
                    tree.atom(id).command,
                    body_to_latex(tree, id, &options.with_mode("math"))
                )
            }),
    );

    // \color, and xcolor's \textcolor (which does not set text mode)
    let color = |style: &Style, args: &[Option<Argument>], ctx: &crate::parse::Context| {
        let v = value_arg(args, 0);
        let mut s = style.clone();
        s.set("verbatimColor", str_or_undefined(serialize_latex_value(v)));
        let red = LatexValue::string("red");
        s.set("color", str_or_null(ctx.to_color(Some(v.unwrap_or(&red)))));
        s
    };
    r.define_function(
        &["color"],
        "{:value}",
        Function::new().apply_style(move |style, _, args, ctx| color(style, args, ctx)),
    );
    r.define_function(
        &["textcolor"],
        "{:value}{content:auto*}",
        Function::new().apply_style(move |style, _, args, ctx| color(style, args, ctx)),
    );

    r.define_function(
        &["boxed"],
        "{content:math}",
        Function::new().create_atom(|p, o| {
            let body = arg(&o, 0);
            let d = BoxData {
                framecolor: Some(LatexValue::string("black")),
                ..Default::default()
            };
            boxed(p, &o, body, d)
        }),
    );

    // the background as a style, so that the background menu edits it
    r.define_function(
        &["colorbox"],
        "{:value}{:text*}",
        Function::new().apply_style(|style, _, args, ctx| {
            let v = value_arg(args, 0);
            let mut s = style.clone();
            s.set(
                "verbatimBackgroundColor",
                str_or_undefined(serialize_latex_value(v)),
            );
            let yellow = LatexValue::string("yellow");
            s.set(
                "backgroundColor",
                str_or_null(ctx.to_background_color(Some(v.unwrap_or(&yellow)))),
            );
            s
        }),
    );

    r.define_function(
        &["fcolorbox"],
        "{frame-color:value}{background-color:value}{content:text}",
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
            }),
    );

    // MathJax's \bbox[background, padding, border:style]{body}
    r.define_function(
        &["bbox"],
        "[:bbox]{body:auto}",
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
                        parameters
                            .push(serialize_latex_value(d.padding.as_ref()).unwrap_or_default());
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
            }),
    );

    // \displaystyle and \textstyle keep the size but change the layout; \scriptstyle and \scriptscriptstyle make
    // it one and two steps smaller
    r.define_function(
        &[
            "displaystyle",
            "textstyle",
            "scriptstyle",
            "scriptscriptstyle",
        ],
        "{:rest}",
        Function::new()
            .create_atom(|p, o| {
                let body = arg(&o, 0);
                plain_atom(p, &o, None, Some(body))
            })
            .serialize(|tree, id, options| {
                let body = body_to_latex(tree, id, options);
                if options.skip_styles {
                    return body;
                }
                format!("{{{}}}", join_latex(&[tree.atom(id).command.clone(), body]))
            }),
    );

    // the sizes are absolute: \Large\Large x is not twice as large; allowed in math and text mode
    r.define_function(
        &[
            "tiny",
            "scriptsize",
            "footnotesize",
            "small",
            "normalsize",
            "large",
            "Large",
            "LARGE",
            "huge",
            "Huge",
        ],
        "",
        Function::new().apply_style(|style, name, _, _| {
            let size = [
                "\\tiny",
                "\\scriptsize",
                "\\footnotesize",
                "\\small",
                "\\normalsize",
                "\\large",
                "\\Large",
                "\\LARGE",
                "\\huge",
                "\\Huge",
            ]
            .iter()
            .position(|s| *s == name)
            .map_or(SVal::Undefined, |i| SVal::Num((i + 1) as f64));
            let mut s = style.clone();
            s.set("fontSize", size);
            s
        }),
    );

    // \fontseries, \fontshape and \fontfamily only work in text mode
    for (command, key, default) in [
        ("fontseries", "fontSeries", "auto"),
        ("fontshape", "fontShape", "auto"),
        ("fontfamily", "fontFamily", "roman"),
    ] {
        r.define_function(
            &[command],
            "{:string}",
            Function::new()
                .if_mode(ParseMode::Text)
                .apply_style(move |style, _, args, _| {
                    let v = args
                        .first()
                        .and_then(Option::as_ref)
                        .and_then(Argument::as_str)
                        .unwrap_or(default);
                    style.clone().with(key, v)
                }),
        );
    }

    // the font commands take effect at once: \selectfont does nothing
    r.define_function(
        &["selectfont"],
        "",
        Function::new()
            .if_mode(ParseMode::Text)
            .apply_style(|style, _, _, _| style.clone()),
    );

    // \bf works in any mode; as in LaTeX 2.09 it overrides the shape and family
    r.define_function(
        &["bf"],
        "{:rest*}",
        styled(&[
            ("fontSeries", "b"),
            ("fontShape", "n"),
            ("fontFamily", "roman"),
        ]),
    );

    // \boldsymbol does not keep the kerning between characters
    r.define_function(
        &["boldsymbol", "bm", "bold"],
        "{:math*}",
        Function::new()
            .apply_mode(ParseMode::Math)
            .apply_style(|style, _, _, _| style.clone())
            .apply_style_to_argument(apply_symbol_bold),
    );

    let text = ParseMode::Text;
    r.define_function(
        &["bfseries"],
        "{:rest*}",
        styled_in(text, &[("fontSeries", "b")]),
    );
    r.define_function(
        &["mdseries"],
        "{:rest*}",
        styled_in(text, &[("fontSeries", "m")]),
    );
    r.define_function(
        &["upshape"],
        "{:rest*}",
        styled_in(text, &[("fontShape", "n")]),
    );
    r.define_function(
        &["slshape"],
        "{:rest*}",
        styled_in(text, &[("fontShape", "sl")]),
    );
    r.define_function(
        &["scshape"],
        "{:rest*}",
        styled_in(text, &[("fontShape", "sc")]),
    );
    r.define_function(
        &["textbf"],
        "{:text*}",
        styled_in(text, &[("fontSeries", "b")]),
    );
    r.define_function(
        &["textmd"],
        "{:text*}",
        styled_in(text, &[("fontSeries", "m")]),
    );
    r.define_function(
        &["textup"],
        "{:text*}",
        styled_in(text, &[("fontShape", "n")]),
    );
    // the normal font of the body text, not necessarily roman
    r.define_function(
        &["textnormal"],
        "{:text*}",
        styled_in(text, &[("fontShape", "n"), ("fontSeries", "m")]),
    );
    r.define_function(
        &["textsl"],
        "{:text*}",
        styled_in(text, &[("fontShape", "sl")]),
    );
    r.define_function(
        &["textit"],
        "{:text*}",
        styled_in(text, &[("fontShape", "it")]),
    );
    r.define_function(
        &["textsc"],
        "{:text*}",
        styled_in(text, &[("fontShape", "sc")]),
    );
    r.define_function(
        &["textrm"],
        "{:text*}",
        styled_in(text, &[("fontFamily", "roman")]),
    );
    r.define_function(
        &["textsf"],
        "{:text*}",
        styled_in(text, &[("fontFamily", "sans-serif")]),
    );
    r.define_function(
        &["texttt"],
        "{:text*}",
        styled_in(text, &[("fontFamily", "monospace")]),
    );

    // \mathbf does nothing in text mode; \mathnormal has the italic correction, \mathit not
    let math = ParseMode::Math;
    for (command, variant, variant_style) in [
        ("mathbf", "normal", "bold"),
        ("mathit", "main", "italic"),
        ("mathnormal", "normal", "italic"),
        ("mathbfit", "main", "bolditalic"),
        ("mathrm", "normal", "up"),
        ("mathsf", "sans-serif", "up"),
        ("mathtt", "monospace", "up"),
    ] {
        r.define_function(
            &[command],
            "{:math*}",
            Function::new()
                .apply_mode(math)
                .apply_style(move |style, _, _, _| {
                    style
                        .clone()
                        .with("variant", variant)
                        .with("variantStyle", variant_style)
                }),
        );
    }

    r.define_function(
        &["it"],
        "{:rest*}",
        styled(&[
            ("fontSeries", "m"),
            ("fontShape", "it"),
            ("fontFamily", "roman"),
            // for math mode
            ("variantStyle", "italic"),
        ]),
    );

    // \rmfamily, \sffamily and \ttfamily do nothing in math mode in LaTeX
    r.define_function(
        &["rmfamily"],
        "{:rest*}",
        styled(&[("fontFamily", "roman")]),
    );
    r.define_function(
        &["sffamily"],
        "{:rest*}",
        styled(&[("fontFamily", "sans-serif")]),
    );
    r.define_function(
        &["ttfamily"],
        "{:rest*}",
        styled(&[("fontFamily", "monospace")]),
    );

    // these do nothing in text mode in LaTeX
    r.define_function(
        &["Bbb", "mathbb"],
        "{:math*}",
        styled(&[("variant", "double-struck"), ("variantStyle", "up")]),
    );
    r.define_function(
        &["frak", "mathfrak"],
        "{:math*}",
        styled(&[("variant", "fraktur"), ("variantStyle", "up")]),
    );
    // \mathcal is upright in LaTeX; \bm makes it bold
    r.define_function(
        &["mathcal"],
        "{:math*}",
        styled(&[("variant", "calligraphic"), ("variantStyle", "up")]),
    );
    r.define_function(
        &["mathscr"],
        "{:math*}",
        styled(&[("variant", "script"), ("variantStyle", "up")]),
    );

    super::styling_layout::register(r);
}
