//! \enclose (MathJax, MathML's menclose) and \cancel, \bcancel, \xcancel, \cancelto. Ported from
//! ui/kernel/src/kernel/latex-commands/enclose.ts and kernel-commands.ts.

use std::sync::OnceLock;

use regex::Regex;

use super::{arg, arg_str};
use crate::parse::atom::{arg_atoms, AtomOptions, EncloseData};
use crate::parse::atoms::new_enclose;
use crate::parse::registry::Function;
use crate::parse::serialize::{body_to_latex, branch_to_latex, supsub_to_latex};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{AtomType, BranchName};

/// JavaScript's `\s` and `\S`, and `.` (no line terminators).
const S: &str = r"[\t\n\x0B\f\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";
const NS: &str = r"[^\t\n\x0B\f\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";
const DOT: &str = r"[^\n\r\x{2028}\x{2029}]";

/// `\s*(\S+)\s+(\S+)\s+(.*)`: width, style and color.
fn shorthand() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!("{S}*({NS}+){S}+({NS}+){S}+({DOT}*)")).expect("shorthand pattern")
    })
}

/// `\s*([a-z]*)\s*=\s*"(.*)"`: an attribute.
fn attribute() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!("{S}*([a-z]*){S}*={S}*\"({DOT}*)\"")).expect("attribute pattern")
    })
}

/// Split at the commas not inside parentheses, as `s.split(/,(?![^(]*\)(?:(?:[^(]*\)){2})*[^"]*$)/)` does
/// ("x, rgb(a, b, c)" gives "x" and " rgb(a, b, c)").
fn split_styles(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut parts = Vec::new();
    let mut start = 0;
    for i in 0..chars.len() {
        if chars[i] == ',' && !lookahead(&chars, i + 1) {
            parts.push(chars[start..i].iter().collect());
            start = i + 1;
        }
    }
    parts.push(chars[start..].iter().collect());
    parts
}

/// The positions just after a `)` reachable from `i` without crossing a `(`.
fn closings(c: &[char], i: usize) -> Vec<usize> {
    let mut result = Vec::new();
    let mut j = i;
    while j < c.len() && c[j] != '(' {
        if c[j] == ')' {
            result.push(j + 1);
        }
        j += 1;
    }
    result
}

fn lookahead(c: &[char], i: usize) -> bool {
    closings(c, i).into_iter().any(|k| pairs(c, k, 0))
}

fn pairs(c: &[char], k: usize, depth: usize) -> bool {
    if !c[k..].contains(&'"') {
        return true;
    }
    if depth > c.len() {
        return false;
    }
    closings(c, k).into_iter().any(|j1| {
        closings(c, j1)
            .into_iter()
            .any(|j2| pairs(c, j2, depth + 1))
    })
}

/// The options of the cancel commands.
fn cancel_data() -> EncloseData {
    EncloseData {
        stroke_color: Some("currentColor".into()),
        stroke_width: Some(String::new()),
        stroke_style: Some("solid".into()),
        border_style: Some("1px solid currentColor".into()),
        backgroundcolor: Some("transparent".into()),
        padding: Some("auto".into()),
        shadow: Some("none".into()),
        ..Default::default()
    }
}

/// The strikes of cancel.sty.
pub(super) fn cancel(notations: &'static [&'static str]) -> Function {
    Function::new().create_atom(move |p, o| {
        let body = arg(&o, 0);
        let notation = notations.iter().map(|n| (n.to_string(), true)).collect();
        new_enclose(
            &mut p.tree,
            &o.command,
            &body,
            notation,
            cancel_data(),
            o.style.clone(),
        )
    })
}

/// MathJax's `\enclose{notations}[style]{body}`: the notations comma or space separated, as menclose's.
pub(super) fn enclose() -> Function {
    Function::new().create_atom(|p, o| {
        let mut d = EncloseData {
            stroke_color: Some("currentColor".into()),
            stroke_width: Some(String::new()),
            stroke_style: Some("solid".into()),
            backgroundcolor: Some("transparent".into()),
            padding: Some("auto".into()),
            shadow: Some("none".into()),
            ..Default::default()
        };
        if let Some(style) = arg_str(&o, 1).filter(|s| !s.is_empty()) {
            for s in split_styles(style) {
                if let Some(m) = shorthand().captures(&s) {
                    d.stroke_width = Some(m[1].to_string());
                    d.stroke_style = Some(m[2].to_string());
                    d.stroke_color = Some(m[3].to_string());
                } else if let Some(m) = attribute().captures(&s) {
                    let v = Some(m[2].to_string());
                    match &m[1] {
                        "mathbackground" => d.backgroundcolor = v,
                        "mathcolor" => d.stroke_color = v,
                        "padding" => d.padding = v,
                        "shadow" => d.shadow = v,
                        _ => {}
                    }
                }
            }
            match d.stroke_style.as_deref() {
                Some("dashed") => d.svg_stroke_style = Some("5,5".into()),
                Some("dotted") => d.svg_stroke_style = Some("1,5".into()),
                _ => {}
            }
        }
        d.border_style = Some(format!(
            "{} {} {}",
            d.stroke_width.as_deref().unwrap_or(""),
            d.stroke_style.as_deref().unwrap_or(""),
            d.stroke_color.as_deref().unwrap_or("")
        ));
        let mut notation: Vec<(String, bool)> = Vec::new();
        for x in arg_str(&o, 0)
            .unwrap_or("")
            .split([',', ' '])
            .filter(|v| !v.is_empty())
        {
            let key = x.to_lowercase();
            if !notation.iter().any(|(k, _)| *k == key) {
                notation.push((key, true));
            }
        }
        let body = arg(&o, 2);
        new_enclose(&mut p.tree, &o.command, &body, notation, d, o.style.clone())
    })
}

/// cancel.sty's `\cancelto{value}{expression}`
pub(super) fn cancel_to() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let body = arg_atoms(o.arg(1));
            let value = arg_atoms(o.arg(0));
            let atom = p.tree.new_atom(AtomOptions {
                type_: Some(AtomType::Mord),
                body: Some(body),
                ..super::atom_options(&o)
            });
            p.tree.set_children(atom, Some(&value), BranchName::Above);
            atom
        })
        .serialize(|tree, id, options| {
            join_latex(&[
                latex_command(
                    "\\cancelto",
                    &[
                        &branch_to_latex(tree, id, BranchName::Above, options),
                        &body_to_latex(tree, id, options),
                    ],
                ),
                supsub_to_latex(tree, id, options),
            ])
        })
}
