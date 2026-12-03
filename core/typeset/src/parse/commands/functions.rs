//! Operators, roots, fractions and big operators. Ported from ui/kernel/src/kernel/latex-commands/functions.ts.
//!
//! Also the small helpers the other definitions files ported with it use: the options a class constructor takes
//! from createAtom's (`{ ...options }`) and the plain Atom of a command.

use crate::parse::atom::{arg_atoms, AtomId, AtomKind, AtomOptions};
use crate::parse::atoms::{
    new_extensible_symbol, new_genfrac, new_middle_delim, new_operator, new_placeholder, new_surd,
    CreateOptions, GenfracOptions,
};
use crate::parse::parser::Parser;
use crate::parse::registers::serialize_latex_value;
use crate::parse::registry::{CreateAtomOptions, Function, Registry};
use crate::parse::serialize::{body_to_latex, branch_to_latex};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{Argument, AtomType, BranchName, Limits, ParseMode};

/// `{ ...options }` for a class constructor: mode, command, style and arguments.
pub(super) fn base(o: &CreateAtomOptions) -> CreateOptions {
    CreateOptions {
        mode: Some(o.mode),
        command: Some(o.command.clone()),
        style: Some(o.style.clone()),
        args: Some(o.args.clone()),
    }
}

/// `{ ...options }` for the Atom constructor.
pub(super) fn atom_options(o: &CreateAtomOptions) -> AtomOptions {
    AtomOptions {
        mode: Some(o.mode),
        command: Some(o.command.clone()),
        style: Some(o.style.clone()),
        args: Some(o.args.clone()),
        ..Default::default()
    }
}

/// `new Atom({ ...options, type, body })`
pub(super) fn plain_atom(
    p: &mut Parser,
    o: &CreateAtomOptions,
    type_: Option<AtomType>,
    body: Option<Vec<AtomId>>,
) -> AtomId {
    p.tree.new_atom(AtomOptions {
        type_,
        body,
        ..atom_options(o)
    })
}

/// argAtoms(options.args[i])
pub(super) fn arg(o: &CreateAtomOptions, i: usize) -> Vec<AtomId> {
    arg_atoms(o.arg(i))
}

/// A string argument, if given.
pub(super) fn arg_str(o: &CreateAtomOptions, i: usize) -> Option<&str> {
    o.arg(i).and_then(Argument::as_str)
}

/// The argument `i` of an atom, as `atom.args[i]`.
pub(super) fn atom_arg(tree: &crate::parse::atom::Tree, id: AtomId, i: usize) -> Option<&Argument> {
    tree.atom(id)
        .args
        .as_ref()
        .and_then(|a| a.get(i))
        .and_then(Option::as_ref)
}

/// A command name without its backslash.
pub(super) fn name(command: &str) -> &str {
    command.strip_prefix('\\').unwrap_or(command)
}

/// `(options) => new OperatorAtom(symbol, { ...options, limits, isFunction, variant, variantStyle })`
fn operator(
    symbol: fn(&str) -> &'static str,
    limits: Limits,
    is_function: bool,
    variant: &'static str,
    variant_style: Option<&'static str>,
) -> impl Fn(&mut Parser, CreateAtomOptions) -> AtomId + Send + Sync + 'static {
    move |p, o| {
        let s = symbol(&o.command);
        let s = if s.is_empty() { name(&o.command) } else { s }.to_string();
        new_operator(
            &mut p.tree,
            &s,
            base(&o),
            is_function,
            Some(variant.into()),
            variant_style.map(str::to_string),
            Some(limits),
        )
    }
}

/// The operator is the command's name.
fn own_name(_: &str) -> &'static str {
    ""
}

const OPERATORS: &[&str] = &[
    "arccos", "arcsin", "arctan", "arctg", "arcctg", "arg", "ch", "cos", "cosh", "cot", "cotg",
    "coth", "ctg", "cth", "csc", "cosec", "deg", "dim", "exp", "gcd", "hom", "inf", "ker", "lb",
    "lg", "ln", "log", "Pr", "sec", "sh", "sin", "sinh", "sup", "tan", "tanh", "tg", "th",
    "arcsec", "arccsc", "arsinh", "arcosh", "artanh", "arcsech", "arccsch",
];

/// The big operators with limits.
fn big_operator(name: &str) -> Option<&'static str> {
    Some(match name {
        "coprod" => "\u{2210}",
        "bigvee" => "\u{22C1}",
        "bigwedge" => "\u{22C0}",
        "biguplus" => "\u{2A04}",
        "bigcap" => "\u{22C2}",
        "bigcup" => "\u{22C3}",
        "intop" => "\u{222B}",
        "prod" => "\u{220F}",
        "sum" => "\u{2211}",
        "bigotimes" => "\u{2A02}",
        "bigoplus" => "\u{2A01}",
        "bigodot" => "\u{2A00}",
        "bigsqcup" => "\u{2A06}",
        "smallint" => "\u{222B}",
        _ => return None,
    })
}

/// The symbols without limits: the uncommon integrals (ui/kernel/data/kernel/rare-integral-symbols.json) and the
/// built-in ones.
const EXTENSIBLE_SYMBOLS: &[(&str, &str)] = &[
    ("varointctrclockwise", "\u{2233}"),
    ("sumint", "\u{2A0B}"),
    ("iiiint", "\u{2A0C}"),
    ("intbar", "\u{2A0D}"),
    ("intBar", "\u{2A0E}"),
    ("fint", "\u{2A0F}"),
    ("cirfnint", "\u{2A10}"),
    ("awint", "\u{2A11}"),
    ("rppolint", "\u{2A12}"),
    ("scpolint", "\u{2A13}"),
    ("npolint", "\u{2A14}"),
    ("pointint", "\u{2A15}"),
    ("quatint", "\u{2A16}"),
    ("intlarhk", "\u{2A17}"),
    ("intx", "\u{2A18}"),
    ("intcap", "\u{2A19}"),
    ("intcup", "\u{2A1A}"),
    ("upint", "\u{2A1B}"),
    ("lowint", "\u{2A1C}"),
    ("int", "\u{222B}"),
    ("iint", "\u{222C}"),
    ("iiint", "\u{222D}"),
    ("oint", "\u{222E}"),
    ("oiint", "\u{222F}"),
    ("oiiint", "\u{2230}"),
    ("intclockwise", "\u{2231}"),
    ("varointclockwise", "\u{2232}"),
    ("ointctrclockwise", "\u{2233}"),
    ("intctrclockwise", "\u{2A11}"),
    ("sqcup", "\u{2294}"),
    ("sqcap", "\u{2293}"),
    ("uplus", "\u{228E}"),
    ("wr", "\u{2240}"),
    ("amalg", "\u{2A3F}"),
    ("Cap", "\u{22D2}"),
    ("Cup", "\u{22D3}"),
    ("doublecap", "\u{22D2}"),
    ("doublecup", "\u{22D3}"),
];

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
fn serialize_infix(
    tree: &crate::parse::atom::Tree,
    id: AtomId,
    options: &crate::parse::serialize::ToLatexOptions,
) -> String {
    join_latex(&[
        branch_to_latex(tree, id, BranchName::Above, options),
        tree.atom(id).command.clone(),
        branch_to_latex(tree, id, BranchName::Below, options),
    ])
}

fn is_one_digit(s: &str) -> bool {
    s.len() == 1 && s.as_bytes()[0].is_ascii_digit()
}

/// Register this file's definitions.
pub fn register(r: &mut Registry) {
    r.define_function(
        OPERATORS,
        "",
        Function::new()
            .is_function()
            .if_mode(ParseMode::Math)
            .create_atom(operator(
                own_name,
                Limits::Adjacent,
                true,
                "main",
                Some("up"),
            )),
    );

    r.define_function(
        &["liminf", "limsup"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(operator(
                |c| {
                    if c == "\\liminf" {
                        "lim inf"
                    } else {
                        "lim sup"
                    }
                },
                Limits::OverUnder,
                false,
                "main",
                None,
            )),
    );

    r.define_function(
        &["lim", "mod"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(operator(own_name, Limits::OverUnder, false, "main", None)),
    );

    // with limits
    r.define_function(
        &["det", "max", "min"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .is_function()
            .create_atom(operator(own_name, Limits::OverUnder, true, "main", None)),
    );

    // from the siunitx package
    r.define_function(
        &["ang"],
        "{:math}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let body = arg(&o, 0);
                plain_atom(p, &o, None, Some(body))
            })
            .serialize(|tree, id, options| {
                format!("\\ang{{{}}}", body_to_latex(tree, id, options))
            }),
    );

    r.define_function(
        &["sqrt"],
        "[index:auto]{radicand:expression}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let body = arg(&o, 1);
                let index = o.arg(0).map(|a| arg_atoms(Some(a)));
                new_surd(&mut p.tree, base(&o), body, index)
            }),
    );

    r.define_function(
        &["frac", "dfrac", "tfrac", "binom", "dbinom", "tbinom"],
        "{:expression}{:expression}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let mut g = GenfracOptions::default();
                match o.command.as_str() {
                    "\\dfrac" | "\\frac" | "\\tfrac" => g.has_bar_line = Some(true),
                    "\\dbinom" | "\\binom" | "\\tbinom" => {
                        g.has_bar_line = Some(false);
                        g.left_delim = Some("(".into());
                        g.right_delim = Some(")".into());
                    }
                    _ => {}
                }
                match o.command.as_str() {
                    "\\dfrac" | "\\dbinom" => g.mathstyle_name = Some("displaystyle".into()),
                    "\\tfrac" | "\\tbinom" => g.mathstyle_name = Some("textstyle".into()),
                    _ => {}
                }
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
            }),
    );

    r.define_function(
        &["cfrac"],
        "[:string]{:expression}{:expression}",
        Function::new()
            .if_mode(ParseMode::Math)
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
            }),
    );

    r.define_function(
        &["brace", "brack"],
        "",
        Function::new()
            .infix()
            .create_atom(|p, o| {
                let brace = o.command == "\\brace";
                let g = GenfracOptions {
                    has_bar_line: Some(false),
                    left_delim: Some(if brace { "\\lbrace" } else { "\\lbrack" }.into()),
                    right_delim: Some(if brace { "\\rbrace" } else { "\\rbrack" }.into()),
                    ..Default::default()
                };
                new_genfrac(&mut p.tree, base(&o), arg(&o, 0), arg(&o, 1), g)
            })
            .serialize(serialize_infix),
    );

    r.define_function(
        &["over", "atop", "choose"],
        "",
        Function::new()
            .infix()
            .create_atom(|p, o| {
                let choose = o.command == "\\choose";
                let g = GenfracOptions {
                    has_bar_line: Some(o.command == "\\over"),
                    left_delim: choose.then(|| "(".to_string()),
                    right_delim: choose.then(|| ")".to_string()),
                    ..Default::default()
                };
                new_genfrac(&mut p.tree, base(&o), arg(&o, 0), arg(&o, 1), g)
            })
            .serialize(serialize_infix),
    );

    r.define_function(
        &["overwithdelims", "atopwithdelims"],
        "{numer:auto}{denom:auto}{left-delim:delim}{right-delim:delim}",
        Function::new()
            .infix()
            .create_atom(|p, o| {
                let g = GenfracOptions {
                    left_delim: Some(arg_str(&o, 2).unwrap_or(".").into()),
                    right_delim: Some(arg_str(&o, 3).unwrap_or(".").into()),
                    // \overwithdelims has the fraction bar, \atopwithdelims none
                    has_bar_line: Some(o.command == "\\overwithdelims"),
                    ..Default::default()
                };
                new_genfrac(&mut p.tree, base(&o), arg(&o, 0), arg(&o, 1), g)
            })
            .serialize(|tree, id, options| {
                let (left, right) = match &tree.atom(id).kind {
                    AtomKind::Genfrac(g) => (g.left_delim.clone(), g.right_delim.clone()),
                    _ => (None, None),
                };
                format!(
                    "{} {}{}{}{}",
                    branch_to_latex(tree, id, BranchName::Above, options),
                    tree.atom(id).command,
                    left.as_deref().unwrap_or("undefined"),
                    right.as_deref().unwrap_or("undefined"),
                    branch_to_latex(tree, id, BranchName::Below, options)
                )
            }),
    );

    r.define_function(
        &["pdiff"],
        "{numerator}{denominator}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let g = GenfracOptions {
                    has_bar_line: Some(true),
                    numer_prefix: Some("\u{2202}".into()),
                    denom_prefix: Some("\u{2202}".into()),
                    ..Default::default()
                };
                new_genfrac(&mut p.tree, base(&o), arg(&o, 0), arg(&o, 1), g)
            })
            .serialize(serialize_infix),
    );

    // limits, symbols
    r.define_function(
        &[
            "sum",
            "prod",
            "bigcup",
            "bigcap",
            "coprod",
            "bigvee",
            "bigwedge",
            "biguplus",
            "bigotimes",
            "bigoplus",
            "bigodot",
            "bigsqcup",
            "intop",
        ],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let symbol = big_operator(name(&o.command)).unwrap_or("");
                new_extensible_symbol(
                    &mut p.tree,
                    symbol,
                    base(&o),
                    false,
                    Some("main".into()),
                    Some(Limits::Auto),
                )
            }),
    );

    // a symbol that does not grow
    r.define_function(
        &["smallint"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                new_operator(
                    &mut p.tree,
                    "\u{222B}",
                    base(&o),
                    false,
                    Some("main".into()),
                    None,
                    Some(Limits::Adjacent),
                )
            }),
    );

    // no limits, symbols (larger in display style, centered on the axis)
    let names: Vec<&str> = EXTENSIBLE_SYMBOLS.iter().map(|(n, _)| *n).collect();
    r.define_function(
        &names,
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let symbol = EXTENSIBLE_SYMBOLS
                    .iter()
                    .find(|(n, _)| *n == name(&o.command))
                    .map_or("", |(_, s)| *s);
                let variant = matches!(symbol, "\u{22D2}" | "\u{22D3}").then(|| "ams".to_string());
                new_extensible_symbol(
                    &mut p.tree,
                    symbol,
                    base(&o),
                    false,
                    variant,
                    Some(Limits::Adjacent),
                )
            }),
    );

    r.define_function(
        &["Re", "Im"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(operator(
                |c| if c == "\\Re" { "\u{211C}" } else { "\u{2111}" },
                Limits::Adjacent,
                true,
                "fraktur",
                None,
            )),
    );

    r.define_function(
        &["middle"],
        "{:delim}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let delim = arg_str(&o, 0).unwrap_or("|").to_string();
                new_middle_delim(&mut p.tree, base(&o), &delim, 1)
            })
            // the delimiter as a token (\middle\vert, \middle|), never braced: TeX wants a delimiter
            .serialize(|tree, id, _| {
                let a = tree.atom(id);
                join_latex(&[a.command.as_str(), a.value.as_deref().unwrap_or("")])
            }),
    );

    r.define_function(
        &["the"],
        "{:value}",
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
            }),
    );
}
