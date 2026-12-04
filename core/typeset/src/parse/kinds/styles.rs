//! Styles, colours, sizes and fonts, math styles, emphasis, tooltips and the commands that keep their argument.
//! Ported from ui/kernel/src/kernel/latex-commands/styling.ts.

use super::{arg, base, plain_atom};
use crate::parse::atom::{AtomKind, Tree};
use crate::parse::atoms::new_tooltip;
use crate::parse::registers::serialize_latex_value;
use crate::parse::registry::Function;
use crate::parse::serialize::{body_to_latex, serialize_atoms};
use crate::parse::tokenizer::join_latex;
use crate::parse::types::{Argument, LatexValue, ParseMode, SVal};

/// The value argument `i` of applyStyle's arguments.
/// A specification that is a number or a dimension (`1pt`): a value, which is no colour (as a value argument reads
/// it).
fn dimension(text: &str) -> Option<LatexValue> {
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let value: f64 = number.parse().ok()?;
    let unit = unit.trim();
    if !(unit.is_empty() || unit.len() == 2 && unit.chars().all(|c| c.is_ascii_lowercase())) {
        return None;
    }
    Some(LatexValue::dimension(crate::parse::types::Dimension {
        dimension: value,
        unit: (!unit.is_empty()).then(|| unit.to_string()),
    }))
}

/// Argument `i` of an xcolor command as a colour: with a colour model in the first argument (`[rgb]{1,0,0}`), the
/// colour that model gives (as `#rrggbb`), else the colour as written.
pub(super) fn color_arg(args: &[Option<Argument>], i: usize) -> Option<LatexValue> {
    let spec = match args.get(i).and_then(Option::as_ref)? {
        Argument::String(s) => dimension(s.trim()).unwrap_or_else(|| LatexValue::string(s.trim())),
        other => other.as_value()?.clone(),
    };
    let model = match args.first().and_then(Option::as_ref) {
        Some(Argument::String(m)) if !m.trim().is_empty() => m.trim(),
        _ => return Some(spec),
    };
    let text = serialize_latex_value(Some(&spec)).unwrap_or_default();
    Some(crate::parse::color::model_color(model, &text).map_or(spec, |c| LatexValue::string(&c)))
}

fn str_or_undefined(s: Option<String>) -> SVal {
    s.map_or(SVal::Undefined, SVal::Str)
}

/// A color of toColor: `null` when the value is not a string.
fn str_or_null(s: Option<String>) -> SVal {
    s.map_or(SVal::Null, SVal::Str)
}

/// `{ ...style, key: value }` for each pair, for what follows or for the argument read in `mode`.
pub(super) fn style(
    mode: Option<ParseMode>,
    set: &'static [(&'static str, &'static str)],
) -> Function {
    let f = Function::new().apply_style(move |style, _, _, _| {
        let mut s = style.clone();
        for (k, v) in set {
            s.set_str(k, v);
        }
        s
    });
    match mode {
        Some(m) => f.apply_mode(m),
        None => f,
    }
}

/// unicode-math's alphabets (`\symbf`): the argument as the atom's body (the layout draws each character by its
/// kind), written back with the command.
pub(super) fn unicode_alphabet() -> Function {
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
            format!("{}{{{body}}}", tree.atom(id).command)
        })
}

/// The font size, 1 (`\tiny`) to 10 (`\Huge`).
pub(super) fn size(size: u8) -> Function {
    Function::new().apply_style(move |style, _, _, _| {
        let mut s = style.clone();
        s.set("fontSize", SVal::Num(f64::from(size)));
        s
    })
}

/// A text font key from the string argument, or its default.
pub(super) fn font_setting(key: &'static str, default: &'static str) -> Function {
    Function::new().apply_style(move |style, _, args, _| {
        let v = args
            .first()
            .and_then(Option::as_ref)
            .and_then(Argument::as_str)
            .unwrap_or(default);
        style.clone().with(key, v)
    })
}

/// The symbol-wide weight of \boldsymbol and \bm, resolved after the inner font selectors and resets, on the
/// argument's atoms and all their descendants.
fn apply_symbol_bold(
    tree: &mut Tree,
    atoms: Vec<crate::parse::AtomId>,
) -> Vec<crate::parse::AtomId> {
    let mut targets = Vec::new();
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

/// \boldsymbol does not keep the kerning between characters.
pub(super) fn bold() -> Function {
    Function::new()
        .apply_mode(ParseMode::Math)
        .apply_style(|style, _, _, _| style.clone())
        .apply_style_to_argument(apply_symbol_bold)
}

/// \color, and xcolor's \textcolor (which does not set text mode).
pub(super) fn color() -> Function {
    Function::new().apply_style(|style, _, args, ctx| {
        let v = color_arg(args, 1);
        let v = v.as_ref();
        let mut s = style.clone();
        s.set("verbatimColor", str_or_undefined(serialize_latex_value(v)));
        let red = LatexValue::string("red");
        s.set("color", str_or_null(ctx.to_color(Some(v.unwrap_or(&red)))));
        s
    })
}

/// The background as a style, so that the background menu edits it.
pub(super) fn color_box() -> Function {
    Function::new().apply_style(|style, _, args, ctx| {
        let v = color_arg(args, 1);
        let v = v.as_ref();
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
    })
}

/// `\text`: the argument in text mode.
pub(super) fn text() -> Function {
    Function::new().apply_mode(ParseMode::Text)
}

/// \displaystyle and \textstyle keep the size but change the layout; \scriptstyle and \scriptscriptstyle make it
/// one and two steps smaller.
pub(super) fn math_style() -> Function {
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
        })
}

/// `\em` (a switch for the rest of the group) and `\emph`, in text and math mode.
pub(super) fn emphasis(switch: bool) -> Function {
    // (the original's \emph takes the second argument, which is never there)
    let body_arg = if switch { 0 } else { 1 };
    Function::new()
        .create_atom(move |p, o| {
            let body = arg(&o, body_arg);
            plain_atom(p, &o, None, Some(body))
        })
        .serialize(move |tree, id, options| {
            let body = body_to_latex(tree, id, options);
            if options.skip_styles {
                body
            } else if switch {
                format!("{{\\em {body}}}")
            } else {
                format!("\\emph{{{body}}}")
            }
        })
}

/// The argument kept with the command: written `\name{body}`, or with the command as written and the body in
/// math mode (`math`).
pub(super) fn wrapped(name: &'static str, math: bool) -> Function {
    Function::new()
        .create_atom(|p, o| {
            let body = arg(&o, 0);
            plain_atom(p, &o, None, Some(body))
        })
        .serialize(move |tree, id, options| {
            if math {
                format!(
                    "{}{{{}}}",
                    tree.atom(id).command,
                    body_to_latex(tree, id, &options.with_mode("math"))
                )
            } else {
                format!("\\{name}{{{}}}", body_to_latex(tree, id, options))
            }
        })
}

/// The argument with a tooltip whose content is in `content` mode.
pub(super) fn tooltip(content: ParseMode) -> Function {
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
