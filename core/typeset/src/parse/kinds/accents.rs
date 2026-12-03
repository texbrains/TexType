//! Math accents (\hat, \widehat, \overarc, \utilde...) and the text accents of plain.tex (\', \^, \"...). Ported
//! from ui/kernel/src/kernel/latex-commands/accents.ts.

use super::{arg, atom_options, base, name};
use crate::commands::kinds::AccentFallback;
use crate::parse::atom::{AtomId, AtomOptions, Tree};
use crate::parse::atoms::{new_accent, new_overunder, OverunderOptions};
use crate::parse::delimiters::atoms_box_type;
use crate::parse::js::{len16, trim};
use crate::parse::parser::Parser;
use crate::parse::registry::{parse_arg_as_string, CreateAtomOptions, Function};
use crate::parse::serialize::ToLatexOptions;
use crate::parse::types::{Args, Argument, AtomType, Limits};

/// `\i` and `\j` stand for their letters.
fn dotless(s: &str) -> String {
    match s {
        "\\i" => "i".into(),
        "\\j" => "j".into(),
        _ => s.to_string(),
    }
}

/// The argument of a text accent (\'e, \' e, \'{e}, \'\i) is one token or a brace group, as TeX reads a macro
/// argument: the letter, and the argument as written.
fn scan_accent_argument(p: &mut Parser) -> Args {
    p.skip_filler();
    if p.match_token("<{>") {
        let s = p.scan_balanced_string();
        p.match_token("<}>");
        return vec![
            Some(Argument::String(dotless(trim(&s)))),
            Some(Argument::String(format!("{{{s}}}"))),
        ];
    }
    let token = match p.peek() {
        None => return vec![None],
        Some(t) if t.starts_with('<') => return vec![None],
        Some(t) => t.to_string(),
    };
    p.get();
    vec![
        Some(Argument::String(dotless(&token))),
        Some(Argument::String(token)),
    ]
}

/// A text accent as written: the command and its argument (args[1], braced or not).
fn serialize_accent(tree: &Tree, id: AtomId, _: &ToLatexOptions) -> String {
    let a = tree.atom(id);
    let written = a
        .args
        .as_ref()
        .and_then(|x| x.get(1))
        .and_then(Option::as_ref)
        .and_then(Argument::as_str);
    let Some(written) = written else {
        return a.command.clone();
    };
    let word = a.command.len() > 1
        && a.command.starts_with('\\')
        && a.command[1..].bytes().all(|b| b.is_ascii_alphabetic());
    if word && written.starts_with(|c: char| c.is_ascii_alphabetic()) {
        format!("{} {written}", a.command)
    } else {
        format!("{}{written}", a.command)
    }
}

/// The size (1 to 4) of a wide accent's picture for the body's text.
fn wide_size(body: &str) -> &'static str {
    let n = len16(body);
    if n > 5 {
        "4"
    } else {
        ["1", "1", "2", "2", "3", "3"][n]
    }
}

/// A math accent of one character.
pub(super) fn accent(char: char) -> Function {
    Function::new().create_atom(move |p, o| {
        let body = arg(&o, 0);
        new_accent(
            &mut p.tree,
            base(&o),
            Some(u32::from(char)),
            None,
            Some(body),
        )
    })
}

/// The picture for the length of the body, named after the command.
pub(super) fn wide_accent() -> Function {
    Function::new().create_atom(|p, o| {
        let body = arg(&o, 0);
        let svg = format!(
            "{}{}",
            name(&o.command),
            wide_size(&parse_arg_as_string(&p.tree, &body))
        );
        new_accent(&mut p.tree, base(&o), None, Some(svg), Some(body))
    })
}

/// An arc over (an accent) or under the body.
pub(super) fn arc(under: bool) -> Function {
    if under {
        return Function::new().create_atom(|p, o| {
            new_overunder(
                &mut p.tree,
                OverunderOptions {
                    mode: Some(o.mode),
                    command: Some(o.command.clone()),
                    style: Some(o.style.clone()),
                    body: Some(arg(&o, 0)),
                    svg_below: Some("underarc".into()),
                    ..Default::default()
                },
            )
        });
    }
    Function::new().create_atom(|p, o| {
        let body = arg(&o, 0);
        new_accent(
            &mut p.tree,
            base(&o),
            None,
            Some("overarc".into()),
            Some(body),
        )
    })
}

/// `\utilde`: a wide tilde under the body.
pub(super) fn under_tilde() -> Function {
    Function::new().create_atom(|p, o| {
        let body = arg(&o, 0);
        let svg = format!(
            "widetilde{}",
            wide_size(&parse_arg_as_string(&p.tree, &body))
        );
        let box_type = atoms_box_type(&p.tree, &body).to_string();
        new_overunder(
            &mut p.tree,
            OverunderOptions {
                mode: Some(o.mode),
                command: Some(o.command.clone()),
                style: Some(o.style.clone()),
                body: Some(body),
                svg_below: Some(svg),
                box_type: Some(box_type),
                ..Default::default()
            },
        )
    })
}

/// A text accent of plain.tex: the accented letter for a known letter, else the fallback.
pub(super) fn text_accent(
    letters: &'static [&'static str],
    accented: &'static [&'static str],
    fallback: AccentFallback,
) -> Function {
    let fallback = move |letter: &str| match fallback {
        AccentFallback::Text(t) => t.to_string(),
        AccentFallback::Before(t) => format!("{t}{letter}"),
    };
    Function::new()
        .parse(scan_accent_argument)
        .serialize(serialize_accent)
        .create_atom(move |p, o: CreateAtomOptions| {
            let letter = o.arg(0).and_then(Argument::as_str).unwrap_or("");
            let value = if letter.is_empty() {
                fallback("")
            } else {
                letters
                    .iter()
                    .position(|k| *k == letter)
                    .map_or_else(|| fallback(letter), |i| accented[i].to_string())
            };
            p.tree.new_atom(AtomOptions {
                type_: Some(AtomType::Mord),
                is_function: false,
                limits: Some(Limits::Adjacent),
                value: Some(value),
                ..atom_options(&o)
            })
        })
}
