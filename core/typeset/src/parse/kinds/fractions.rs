//! Fractions: `\frac` and its forms, `\cfrac`, the infix forms of TeX (`\over`, `\above`...), amsmath's
//! `\genfrac` and the partial derivative. Ported from ui/kernel/src/kernel/latex-commands/functions.ts and
//! kernel-commands.ts.

use std::sync::OnceLock;

use regex::Regex;

use super::kernel_xparse::JS_SPACE;
use super::{arg, arg_str, base};
use crate::parse::atom::{arg_atoms, AtomId, AtomKind, Tree};
use crate::parse::atoms::{new_genfrac, new_placeholder, GenfracOptions};
use crate::parse::js::{parse_float, trim};
use crate::parse::parser::Parser;
use crate::parse::registers::serialize_latex_value;
use crate::parse::registry::{CreateAtomOptions, Function};
use crate::parse::serialize::{branch_to_latex, ToLatexOptions};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{Args, Argument, BranchName, Dimension, LatexValue};

type Delims = Option<(&'static str, &'static str)>;

/// The numerator and denominator, a placeholder for one not given.
fn fraction_parts(p: &mut Parser, o: &CreateAtomOptions, i: usize) -> (Vec<AtomId>, Vec<AtomId>) {
    let part = |p: &mut Parser, i: usize| match o.arg(i) {
        None => vec![new_placeholder(&mut p.tree, None, None)],
        a => arg_atoms(a),
    };
    let above = part(p, i);
    let below = part(p, i + 1);
    (above, below)
}

/// `aboveToLatex`, `command`, `belowToLatex` joined.
fn serialize_infix(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    join_latex(&[
        branch_to_latex(tree, id, BranchName::Above, options),
        tree.atom(id).command.clone(),
        branch_to_latex(tree, id, BranchName::Below, options),
    ])
}

fn is_one_digit(s: &str) -> bool {
    s.len() == 1 && s.as_bytes()[0].is_ascii_digit()
}

fn delimiter(d: Option<&'static str>) -> Option<String> {
    d.map(str::to_string)
}

/// `\frac{a}{b}`; one-digit parts are written `\frac12`.
pub(super) fn command(bar: bool, delims: Delims, style: Option<&'static str>) -> Function {
    Function::new()
        .create_atom(move |p, o| {
            let g = GenfracOptions {
                has_bar_line: Some(bar),
                left_delim: delimiter(delims.map(|d| d.0)),
                right_delim: delimiter(delims.map(|d| d.1)),
                mathstyle_name: style.map(str::to_string),
                ..Default::default()
            };
            let (above, below) = fraction_parts(p, &o, 0);
            new_genfrac(&mut p.tree, base(&o), above, below, g)
        })
        .serialize(|tree, id, options| {
            let numer = branch_to_latex(tree, id, BranchName::Above, options);
            let denom = branch_to_latex(tree, id, BranchName::Below, options);
            let command = &tree.atom(id).command;
            if is_one_digit(&numer) && is_one_digit(&denom) {
                return format!("{command}{numer}{denom}");
            }
            latex_command(command, &[&numer, &denom])
        })
}

/// `\cfrac[l|r]{a}{b}`
pub(super) fn continued() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let mut g = GenfracOptions {
                has_bar_line: Some(true),
                continuous_fraction: Some(true),
                ..Default::default()
            };
            match arg_str(&o, 0) {
                Some("r") => g.align = Some("right".into()),
                Some("l") => g.align = Some("left".into()),
                _ => {}
            }
            let (above, below) = fraction_parts(p, &o, 1);
            new_genfrac(&mut p.tree, base(&o), above, below, g)
        })
        .serialize(|tree, id, options| {
            let numer = branch_to_latex(tree, id, BranchName::Above, options);
            let denom = branch_to_latex(tree, id, BranchName::Below, options);
            // keep amsmath's [l]/[r] numerator position
            let position = match &tree.atom(id).kind {
                AtomKind::Genfrac(g) if g.align == "left" => "[l]",
                AtomKind::Genfrac(g) if g.align == "right" => "[r]",
                _ => "",
            };
            let command = format!("{}{position}", tree.atom(id).command);
            latex_command(&command, &[&numer, &denom])
        })
}

/// `a \over b`, `\atop`, `\choose`, `\brace`, `\brack`
pub(super) fn infix(bar: bool, delims: Delims) -> Function {
    Function::new()
        .infix()
        .create_atom(move |p, o| {
            let g = GenfracOptions {
                has_bar_line: Some(bar),
                left_delim: delimiter(delims.map(|d| d.0)),
                right_delim: delimiter(delims.map(|d| d.1)),
                ..Default::default()
            };
            new_genfrac(&mut p.tree, base(&o), arg(&o, 0), arg(&o, 1), g)
        })
        .serialize(serialize_infix)
}

/// `a \overwithdelims() b`, `\atopwithdelims` (no bar)
pub(super) fn infix_delims(bar: bool) -> Function {
    Function::new()
        .infix()
        .create_atom(move |p, o| {
            let g = GenfracOptions {
                left_delim: Some(arg_str(&o, 2).unwrap_or(".").into()),
                right_delim: Some(arg_str(&o, 3).unwrap_or(".").into()),
                has_bar_line: Some(bar),
                ..Default::default()
            };
            new_genfrac(&mut p.tree, base(&o), arg(&o, 0), arg(&o, 1), g)
        })
        .serialize(|tree, id, options| {
            let (left, right) = delims_of(tree, id);
            format!(
                "{} {}{}{}{}",
                branch_to_latex(tree, id, BranchName::Above, options),
                tree.atom(id).command,
                left.as_deref().unwrap_or("undefined"),
                right.as_deref().unwrap_or("undefined"),
                branch_to_latex(tree, id, BranchName::Below, options)
            )
        })
}

fn delims_of(tree: &Tree, id: AtomId) -> (Option<String>, Option<String>) {
    match &tree.atom(id).kind {
        AtomKind::Genfrac(g) => (g.left_delim.clone(), g.right_delim.clone()),
        _ => (None, None),
    }
}

fn bar_thickness(tree: &Tree, id: AtomId) -> Option<LatexValue> {
    match &tree.atom(id).kind {
        AtomKind::Genfrac(g) => g.bar_thickness.clone(),
        _ => None,
    }
}

fn zero() -> LatexValue {
    LatexValue::dimension(Dimension::new(0.0, None))
}

/// serializeLatexValue in a template string (`undefined` when it has none).
fn value_text(v: Option<&LatexValue>) -> String {
    serialize_latex_value(v).unwrap_or_else(|| "undefined".into())
}

/// TeX's `a \above <dimen> b` and `a \abovewithdelims <delim><delim><dimen> b`.
pub(super) fn above(delims: bool) -> Function {
    let thickness_arg = if delims { 4 } else { 2 };
    Function::new()
        .infix()
        .create_atom(move |p, o| {
            let numer = arg_atoms(o.arg(0));
            let denom = arg_atoms(o.arg(1));
            let delim = |i: usize| Some(arg_str(&o, i).unwrap_or(".").to_string());
            let thickness = o
                .arg(thickness_arg)
                .and_then(Argument::as_value)
                .cloned()
                .unwrap_or_else(zero);
            let g = GenfracOptions {
                left_delim: if delims { delim(2) } else { None },
                right_delim: if delims { delim(3) } else { None },
                has_bar_line: Some(true),
                bar_thickness: Some(thickness),
                ..Default::default()
            };
            new_genfrac(&mut p.tree, base(&o), numer, denom, g)
        })
        .serialize(move |tree, id, options| {
            let thickness = bar_thickness(tree, id).unwrap_or_else(zero);
            let above = branch_to_latex(tree, id, BranchName::Above, options);
            let below = branch_to_latex(tree, id, BranchName::Below, options);
            if !delims {
                return format!("{above} \\above {} {below}", value_text(Some(&thickness)));
            }
            let (left, right) = delims_of(tree, id);
            format!(
                "{above} \\abovewithdelims{}{} {} {below}",
                left.unwrap_or_else(|| "undefined".into()),
                right.unwrap_or_else(|| "undefined".into()),
                value_text(Some(&thickness)),
            )
        })
}

/// A brace-delimited argument as written (\genfrac's delimiters, thickness and style).
fn raw_argument(p: &mut Parser) -> String {
    p.skip_filler();
    if !p.match_token("<{>") {
        return if p.end() { String::new() } else { p.get() };
    }
    let s = p.scan_balanced_string();
    p.match_token("<}>");
    trim(&s).to_string()
}

/// A TeX dimension written as text ("1pt", ".5ex"), or None when it is not one.
fn dimension_of(s: &str) -> Option<Dimension> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(&format!(
            r"^{S}*([-+]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)){S}*(pt|mm|cm|ex|em|bp|dd|pc|in|mu|px|sp){S}*$",
            S = JS_SPACE
        ))
        .expect("dimension pattern")
    });
    let m = re.captures(s)?;
    Some(Dimension::new(parse_float(&m[1]), Some(&m[2])))
}

/// The atom's argument `i` as a string ('' if none).
fn written(tree: &Tree, id: AtomId, i: usize) -> String {
    super::atom_arg(tree, id, i)
        .and_then(Argument::as_str)
        .unwrap_or("")
        .to_string()
}

/// amsmath's `\genfrac{left}{right}{thickness}{style}{num}{den}`
pub(super) fn general() -> Function {
    Function::new()
        .parse(|p| {
            let mut args: Args = (0..4)
                .map(|_| Some(Argument::String(raw_argument(p))))
                .collect();
            args.push(p.scan_argument("expression"));
            args.push(p.scan_argument("expression"));
            args
        })
        .create_atom(|p, o| {
            let s = |i: usize| arg_str(&o, i).unwrap_or("").to_string();
            let (left, right, thickness, style) = (s(0), s(1), s(2), s(3));
            let mathstyle = match trim(&style) {
                "0" => Some("displaystyle"),
                "1" => Some("textstyle"),
                "2" => Some("scriptstyle"),
                "3" => Some("scriptscriptstyle"),
                _ => None,
            };
            let bar = dimension_of(&thickness);
            let has_bar_line = !bar.as_ref().is_some_and(|b| b.dimension == 0.0);
            let above = arg_atoms(o.arg(4));
            let below = arg_atoms(o.arg(5));
            new_genfrac(
                &mut p.tree,
                base(&o),
                above,
                below,
                GenfracOptions {
                    left_delim: Some(left).filter(|x| !x.is_empty()),
                    right_delim: Some(right).filter(|x| !x.is_empty()),
                    has_bar_line: Some(has_bar_line),
                    bar_thickness: bar.map(LatexValue::dimension),
                    mathstyle_name: mathstyle.map(str::to_string),
                    ..Default::default()
                },
            )
        })
        .serialize(|tree, id, options| {
            format!(
                "\\genfrac{{{}}}{{{}}}{{{}}}{{{}}}{{{}}}{{{}}}",
                written(tree, id, 0),
                written(tree, id, 1),
                written(tree, id, 2),
                written(tree, id, 3),
                branch_to_latex(tree, id, BranchName::Above, options),
                branch_to_latex(tree, id, BranchName::Below, options)
            )
        })
}

/// `\pdiff{f}{x}`: ∂ before the numerator and the denominator.
pub(super) fn partial() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let g = GenfracOptions {
                has_bar_line: Some(true),
                numer_prefix: Some("\u{2202}".into()),
                denom_prefix: Some("\u{2202}".into()),
                ..Default::default()
            };
            new_genfrac(&mut p.tree, base(&o), arg(&o, 0), arg(&o, 1), g)
        })
        .serialize(serialize_infix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::types::ValueKind;

    #[test]
    fn dimensions_read_as_tex_writes_them() {
        assert_eq!(
            dimension_of(" .5ex "),
            Some(Dimension::new(0.5, Some("ex")))
        );
        assert_eq!(dimension_of("0pt"), Some(Dimension::new(0.0, Some("pt"))));
        assert_eq!(dimension_of("1 furlong"), None);
        assert!(matches!(
            zero().kind,
            ValueKind::Dimension(Dimension { unit: None, .. })
        ));
    }
}
