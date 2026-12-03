//! Math accents (\hat, \widehat, \overarc, \utilde...) and the text accents of plain.tex (\', \^, \"...). Ported
//! from ui/kernel/src/kernel/latex-commands/accents.ts.

use super::functions::{arg, atom_options, base, name};
use crate::parse::atom::{AtomId, AtomOptions, Tree};
use crate::parse::atoms::{new_accent, new_overunder, OverunderOptions};
use crate::parse::delimiters::atoms_box_type;
use crate::parse::js::{len16, trim};
use crate::parse::parser::Parser;
use crate::parse::registry::{parse_arg_as_string, CreateAtomOptions, Function, Registry};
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

/// The letters the accents of plain.tex know.
const VOWELS: [&str; 10] = ["a", "e", "i", "o", "u", "A", "E", "I", "O", "U"];

const ACCENTS: &[(&str, u32)] = &[
    ("acute", 0x02ca),
    ("grave", 0x02cb),
    ("dot", 0x02d9),
    ("ddot", 0x00a8),
    ("dddot", 0x20db),
    ("ddddot", 0x20dc),
    ("mathring", 0x02da),
    ("tilde", 0x007e),
    ("bar", 0x02c9),
    ("breve", 0x02d8),
    ("check", 0x02c7),
    ("hat", 0x005e),
    ("vec", 0x20d7),
];

/// The size (1 to 4) of a wide accent's picture for the body's text.
fn wide_size(body: &str) -> &'static str {
    let n = len16(body);
    if n > 5 {
        "4"
    } else {
        ["1", "1", "2", "2", "3", "3"][n]
    }
}

/// A text accent: the accented letter for a known letter, else `fallback` (given the letter).
fn text_accent(
    letters: &'static [&'static str],
    accented: &'static [&'static str],
    fallback: fn(&str) -> String,
) -> Function {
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

/// Register this file's definitions.
pub fn register(r: &mut Registry) {
    let names: Vec<&str> = ACCENTS.iter().map(|(n, _)| *n).collect();
    r.define_function(
        &names,
        "{body:auto}",
        Function::new().create_atom(|p, o| {
            let accent = ACCENTS
                .iter()
                .find(|(n, _)| *n == name(&o.command))
                .map(|(_, c)| *c);
            let body = arg(&o, 0);
            new_accent(&mut p.tree, base(&o), accent, None, Some(body))
        }),
    );

    // the picture for the length of the body
    r.define_function(
        &["widehat", "widecheck", "widetilde"],
        "{body:auto}",
        Function::new().create_atom(|p, o| {
            let body = arg(&o, 0);
            let svg = format!(
                "{}{}",
                name(&o.command),
                wide_size(&parse_arg_as_string(&p.tree, &body))
            );
            new_accent(&mut p.tree, base(&o), None, Some(svg), Some(body))
        }),
    );

    r.define_function(
        &["overarc", "overparen", "wideparen"],
        "{body:auto}",
        Function::new().create_atom(|p, o| {
            let body = arg(&o, 0);
            new_accent(
                &mut p.tree,
                base(&o),
                None,
                Some("overarc".into()),
                Some(body),
            )
        }),
    );
    r.define_function(
        &["underarc", "underparen"],
        "{body:auto}",
        Function::new().create_atom(|p, o| {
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
        }),
    );

    r.define_function(
        &["utilde"],
        "{body:auto}",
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
        }),
    );

    // from plain.tex
    r.define_function(
        &["^"],
        "{:string}",
        text_accent(
            &VOWELS,
            &[
                "\u{e2}", "\u{ea}", "\u{ee}", "\u{f4}", "\u{fb}", "\u{c2}", "\u{ca}", "\u{ce}",
                "\u{d4}", "\u{db}",
            ],
            |_| "^".into(),
        ),
    );
    r.define_function(
        &["`"],
        "{:string}",
        text_accent(
            &VOWELS,
            &[
                "\u{e0}", "\u{e8}", "\u{ec}", "\u{f2}", "\u{f9}", "\u{c0}", "\u{c8}", "\u{cc}",
                "\u{d2}", "\u{d9}",
            ],
            |_| "`".into(),
        ),
    );
    r.define_function(
        &["'"],
        "{:string}",
        text_accent(
            &VOWELS,
            &[
                "\u{e1}", "\u{e9}", "\u{ed}", "\u{f3}", "\u{fa}", "\u{c1}", "\u{c9}", "\u{cd}",
                "\u{d3}", "\u{da}",
            ],
            |_| "'".into(),
        ),
    );
    // (the original has \"I give \"E's letter)
    r.define_function(
        &["\""],
        "{:string}",
        text_accent(
            &VOWELS,
            &[
                "\u{e4}", "\u{eb}", "\u{ef}", "\u{f6}", "\u{fc}", "\u{c4}", "\u{cb}", "\u{cb}",
                "\u{d6}", "\u{dc}",
            ],
            |l| format!("\"{l}"),
        ),
    );
    // a single dot above; i, u and U take a combining dot before the letter
    r.define_function(
        &["."],
        "{:string}",
        text_accent(
            &VOWELS,
            &[
                "\u{227}",
                "\u{117}",
                "\u{307}\u{69}",
                "\u{22f}",
                "\u{307}\u{75}",
                "\u{226}",
                "\u{116}",
                "\u{130}",
                "\u{22e}",
                "\u{307}\u{55}",
            ],
            |l| format!(".{l}"),
        ),
    );
    // a macron
    r.define_function(
        &["="],
        "{:string}",
        text_accent(
            &VOWELS,
            &[
                "\u{101}", "\u{113}", "\u{12b}", "\u{14d}", "\u{16b}", "\u{100}", "\u{112}",
                "\u{12a}", "\u{14c}", "\u{16a}",
            ],
            |l| format!("={l}"),
        ),
    );
    r.define_function(
        &["~"],
        "{:string}",
        text_accent(
            &["n", "N", "a", "o", "A", "O"],
            &["\u{f1}", "\u{d1}", "\u{e3}", "\u{f5}", "\u{c3}", "\u{d5}"],
            |_| "\u{b4}".into(),
        ),
    );
    r.define_function(
        &["c"],
        "{:string}",
        text_accent(&["c", "C"], &["\u{e7}", "\u{c7}"], |_| String::new()),
    );
}
