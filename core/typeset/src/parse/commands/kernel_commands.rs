//! Commands of amsmath, mathtools, cancel, stmaryrd, upgreek and tensor that MathLive does not define, and the
//! internal commands of \ce. The layout engine sets each one as the package's TeX code does; here they parse,
//! keep their source and keep the user's content in editable branches. Ported from
//! ui/kernel/src/kernel/latex-commands/kernel-commands.ts.

use std::sync::OnceLock;

use regex::Regex;

use super::kernel_xparse::JS_SPACE;
use crate::parse::atom::{arg_atoms, AtomId, AtomKind, AtomOptions, Tree};
use crate::parse::atoms::{new_genfrac, new_spacing, new_subsup, CreateOptions, GenfracOptions};
use crate::parse::js::{parse_float, trim};
use crate::parse::parser::Parser;
use crate::parse::registers::serialize_latex_value;
use crate::parse::registry::{CreateAtomOptions, Function, Registry};
use crate::parse::serialize::{body_to_latex, branch_to_latex, supsub_to_latex, ToLatexOptions};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{
    Args, Argument, AtomType, BranchName, Dimension, LatexValue, Limits, ParseMode,
};

/// upgreek.sty (Euler option): upright Greek letters
const UPGREEK: &[(&str, u32, &str, &str)] = &[
    ("\\upalpha", 0x03b1, "", ""),
    ("\\upbeta", 0x03b2, "", ""),
    ("\\upgamma", 0x03b3, "", ""),
    ("\\updelta", 0x03b4, "", ""),
    ("\\upepsilon", 0x03f5, "", ""),
    ("\\upvarepsilon", 0x03b5, "", ""),
    ("\\upzeta", 0x03b6, "", ""),
    ("\\upeta", 0x03b7, "", ""),
    ("\\uptheta", 0x03b8, "", ""),
    ("\\upvartheta", 0x03d1, "", ""),
    ("\\upiota", 0x03b9, "", ""),
    ("\\upkappa", 0x03ba, "", ""),
    ("\\uplambda", 0x03bb, "", ""),
    ("\\upmu", 0x03bc, "", ""),
    ("\\upnu", 0x03bd, "", ""),
    ("\\upxi", 0x03be, "", ""),
    ("\\uppi", 0x03c0, "", ""),
    ("\\upvarpi", 0x03d6, "", ""),
    ("\\uprho", 0x03c1, "", ""),
    ("\\upvarrho", 0x03f1, "", ""),
    ("\\upsigma", 0x03c3, "", ""),
    ("\\upvarsigma", 0x03c2, "", ""),
    ("\\uptau", 0x03c4, "", ""),
    ("\\upupsilon", 0x03c5, "", ""),
    ("\\upphi", 0x03d5, "", ""),
    ("\\upvarphi", 0x03c6, "", ""),
    ("\\upchi", 0x03c7, "", ""),
    ("\\uppsi", 0x03c8, "", ""),
    ("\\upomega", 0x03c9, "", ""),
    ("\\Upgamma", 0x0393, "", ""),
    ("\\Updelta", 0x0394, "", ""),
    ("\\Uptheta", 0x0398, "", ""),
    ("\\Uplambda", 0x039b, "", ""),
    ("\\Upxi", 0x039e, "", ""),
    ("\\Uppi", 0x03a0, "", ""),
    ("\\Upsigma", 0x03a3, "", ""),
    ("\\Upupsilon", 0x03a5, "", ""),
    ("\\Upphi", 0x03a6, "", ""),
    ("\\Uppsi", 0x03a8, "", ""),
    ("\\Upomega", 0x03a9, "", ""),
];

/// stmaryrd.sty symbols the kernel did not have (the others are in symbols.rs)
const STMARYRD: &[(&str, u32, &str, &str)] = &[
    ("\\llparenthesis", 0x2987, "mopen", ""),
    ("\\rrparenthesis", 0x2988, "mclose", ""),
    ("\\varcurlyvee", 0x22ce, "mbin", ""),
    ("\\varcurlywedge", 0x22cf, "mbin", ""),
    ("\\shortleftarrow", 0x2190, "mrel", ""),
    ("\\shortrightarrow", 0x2192, "mrel", ""),
    ("\\shortuparrow", 0x2191, "mrel", ""),
    ("\\shortdownarrow", 0x2193, "mrel", ""),
    ("\\varoplus", 0x2295, "mbin", ""),
    ("\\varominus", 0x2296, "mbin", ""),
    ("\\varotimes", 0x2297, "mbin", ""),
    ("\\varoslash", 0x2298, "mbin", ""),
    ("\\varodot", 0x2299, "mbin", ""),
    ("\\varocircle", 0x229a, "mbin", ""),
    ("\\varobslash", 0x29b8, "mbin", ""),
    ("\\obslash", 0x29b8, "mbin", ""),
    ("\\obar", 0x233d, "mbin", ""),
    ("\\olessthan", 0x29c0, "mbin", ""),
    ("\\ogreaterthan", 0x29c1, "mbin", ""),
    ("\\boxempty", 0x25a1, "mbin", ""),
    ("\\Mapsto", 0x2907, "mrel", ""),
    ("\\llfloor", 0x230a, "mopen", ""),
    ("\\rrfloor", 0x230b, "mclose", ""),
    ("\\llceil", 0x2308, "mopen", ""),
    ("\\rrceil", 0x2309, "mclose", ""),
    ("\\bigsqcap", 0x2a05, "mop", ""),
];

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

fn create(o: &CreateAtomOptions) -> CreateOptions {
    CreateOptions {
        mode: Some(o.mode),
        command: Some(o.command.clone()),
        style: Some(o.style.clone()),
        args: Some(o.args.clone()),
    }
}

/// `new Atom({ ...options, type })`
fn atom_options(o: &CreateAtomOptions, type_: AtomType) -> AtomOptions {
    AtomOptions {
        type_: Some(type_),
        mode: Some(o.mode),
        command: Some(o.command.clone()),
        style: Some(o.style.clone()),
        args: Some(o.args.clone()),
        ..Default::default()
    }
}

fn spacing() -> Function {
    Function::new().create_atom(|p, o| new_spacing(&mut p.tree, create(&o), None, false))
}

/// The atom's argument `i` as a string ('' if none).
fn arg_str(tree: &Tree, id: AtomId, i: usize) -> String {
    tree.atom(id)
        .args
        .as_ref()
        .and_then(|a| a.get(i))
        .and_then(Option::as_ref)
        .and_then(Argument::as_str)
        .unwrap_or("")
        .to_string()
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

/// `\cmd[a][b]{body}` and the scripts the atom carries (optional arguments kept as written).
fn with_options(tree: &Tree, id: AtomId, options: &ToLatexOptions, default_mode: &str) -> String {
    let a = tree.atom(id);
    let mut result = a.command.clone();
    for i in 0..2 {
        let opt = match a
            .args
            .as_ref()
            .and_then(|x| x.get(i))
            .and_then(Option::as_ref)
        {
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

/// tensor.sty's index string up to `close`: one subsup atom per index, in the order written (the order sets
/// the staggering); misordered index tokens are dropped.
fn scan_index_items(p: &mut Parser, close: &str) -> Vec<AtomId> {
    let mut items = Vec::new();
    while !p.end() && !p.match_token(close) {
        p.skip_filler();
        if p.match_token(close) {
            break;
        }
        let branch = if p.match_token("^") {
            BranchName::Superscript
        } else if p.match_token("_") {
            BranchName::Subscript
        } else {
            p.get();
            continue;
        };
        let style = p.style();
        let item = new_subsup(&mut p.tree, Some(style));
        let arg = p.scan_argument("math");
        let atoms = arg_atoms(arg.as_ref());
        p.tree.set_children(item, Some(&atoms), branch);
        items.push(item);
    }
    items
}

/// tensor.sty's index string `{^a_b^c}`, or None when no brace follows.
fn scan_indices(p: &mut Parser) -> Option<Vec<AtomId>> {
    p.skip_filler();
    if !p.match_token("<{>") {
        return None;
    }
    Some(scan_index_items(p, "<}>"))
}

/// A mord atom with a body and its above and below branches.
fn mord_with(
    p: &mut Parser,
    o: &CreateAtomOptions,
    type_: AtomType,
    body: Option<Vec<AtomId>>,
    above: Option<Vec<AtomId>>,
    below: Option<Vec<AtomId>>,
) -> AtomId {
    let mut options = atom_options(o, type_);
    options.body = body;
    let atom = p.tree.new_atom(options);
    if let Some(a) = above {
        p.tree.set_children(atom, Some(&a), BranchName::Above);
    }
    if let Some(b) = below {
        p.tree.set_children(atom, Some(&b), BranchName::Below);
    }
    atom
}

/// A text-mode argument in an \hbox (\fbox, \hbox, \framebox): a mord in math mode.
fn hbox(p: &mut Parser, o: CreateAtomOptions, arg: usize) -> AtomId {
    let mut options = atom_options(&o, AtomType::Mord);
    options.body = Some(arg_atoms(o.arg(arg)));
    options.mode = Some(ParseMode::Math);
    p.tree.new_atom(options)
}

fn genfrac() -> Function {
    Function::new()
        .if_mode(ParseMode::Math)
        .parse(|p| {
            let mut args: Args = (0..4)
                .map(|_| Some(Argument::String(raw_argument(p))))
                .collect();
            args.push(p.scan_argument("expression"));
            args.push(p.scan_argument("expression"));
            args
        })
        .create_atom(|p, o| {
            let s = |i: usize| {
                o.arg(i)
                    .and_then(Argument::as_str)
                    .unwrap_or("")
                    .to_string()
            };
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
                create(&o),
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
                arg_str(tree, id, 0),
                arg_str(tree, id, 1),
                arg_str(tree, id, 2),
                arg_str(tree, id, 3),
                branch_to_latex(tree, id, BranchName::Above, options),
                branch_to_latex(tree, id, BranchName::Below, options)
            )
        })
}

fn value_arg(o: &CreateAtomOptions, i: usize) -> Option<LatexValue> {
    o.arg(i).and_then(Argument::as_value).cloned()
}

fn above() -> Function {
    Function::new()
        .infix()
        .create_atom(|p, o| {
            let numer = arg_atoms(o.arg(0));
            let denom = arg_atoms(o.arg(1));
            let thickness = value_arg(&o, 2).unwrap_or_else(zero);
            new_genfrac(
                &mut p.tree,
                create(&o),
                numer,
                denom,
                GenfracOptions {
                    has_bar_line: Some(true),
                    bar_thickness: Some(thickness),
                    ..Default::default()
                },
            )
        })
        .serialize(|tree, id, options| {
            let thickness = bar_thickness(tree, id).unwrap_or_else(zero);
            format!(
                "{} \\above {} {}",
                branch_to_latex(tree, id, BranchName::Above, options),
                value_text(Some(&thickness)),
                branch_to_latex(tree, id, BranchName::Below, options)
            )
        })
}

fn abovewithdelims() -> Function {
    Function::new()
        .infix()
        .create_atom(|p, o| {
            let numer = arg_atoms(o.arg(0));
            let denom = arg_atoms(o.arg(1));
            let delim = |i: usize| {
                o.arg(i)
                    .and_then(Argument::as_str)
                    .unwrap_or(".")
                    .to_string()
            };
            let thickness = value_arg(&o, 4).unwrap_or_else(zero);
            new_genfrac(
                &mut p.tree,
                create(&o),
                numer,
                denom,
                GenfracOptions {
                    left_delim: Some(delim(2)),
                    right_delim: Some(delim(3)),
                    has_bar_line: Some(true),
                    bar_thickness: Some(thickness),
                    ..Default::default()
                },
            )
        })
        .serialize(|tree, id, options| {
            let (left, right) = match &tree.atom(id).kind {
                AtomKind::Genfrac(g) => (g.left_delim.clone(), g.right_delim.clone()),
                _ => (None, None),
            };
            let thickness = bar_thickness(tree, id).unwrap_or_else(zero);
            format!(
                "{} \\abovewithdelims{}{} {} {}",
                branch_to_latex(tree, id, BranchName::Above, options),
                left.unwrap_or_else(|| "undefined".into()),
                right.unwrap_or_else(|| "undefined".into()),
                value_text(Some(&thickness)),
                branch_to_latex(tree, id, BranchName::Below, options)
            )
        })
}

fn tensor() -> Function {
    Function::new()
        .if_mode(ParseMode::Math)
        .parse(|p| {
            p.skip_filler();
            // the prescripts: an index string up to the closing bracket
            let pre = if p.match_token("[") {
                Some(Argument::Atoms(scan_index_items(p, "]")))
            } else {
                None
            };
            let nucleus = p.scan_argument("math");
            let indices = scan_indices(p).unwrap_or_default();
            vec![pre, nucleus, Some(Argument::Atoms(indices))]
        })
        .create_atom(|p, o| {
            let body = arg_atoms(o.arg(1));
            let pre = match o.arg(0) {
                Some(Argument::Atoms(a)) => Some(a.clone()),
                _ => None,
            };
            let below = match o.arg(2) {
                Some(Argument::Atoms(a)) => a.clone(),
                _ => Vec::new(),
            };
            mord_with(p, &o, AtomType::Mord, Some(body), pre, Some(below))
        })
        .serialize(|tree, id, options| {
            let pre = if tree.branch(id, BranchName::Above).is_some() {
                format!(
                    "[{}]",
                    branch_to_latex(tree, id, BranchName::Above, options)
                )
            } else {
                String::new()
            };
            format!(
                "{}{pre}{{{}}}{{{}}}",
                tree.atom(id).command,
                body_to_latex(tree, id, options),
                branch_to_latex(tree, id, BranchName::Below, options)
            )
        })
}

/// Register the definitions of kernel-commands.ts, in its order.
pub fn register(r: &mut Registry) {
    r.define_symbols(UPGREEK, "mord", "");
    r.define_symbols(STMARYRD, "", "");

    // amsmath \genfrac{left}{right}{thickness}{style}{num}{den}
    r.define_function(&["genfrac"], "", genfrac());
    // TeX's \above <dimen> and \abovewithdelims <delim><delim><dimen>
    r.define_function(
        &["above"],
        "{numer:auto}{denom:auto}{thickness:value}",
        above(),
    );
    r.define_function(
        &["abovewithdelims"],
        "{numer:auto}{denom:auto}{left-delim:delim}{right-delim:delim}{thickness:value}",
        abovewithdelims(),
    );

    // mathtools \overbracket[rule thickness][bracket height]{arg}, \underbracket
    r.define_function(
        &["overbracket", "underbracket"],
        "[:value][:value]{:auto}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let mut options = atom_options(&o, AtomType::Mord);
                options.body = Some(arg_atoms(o.arg(2)));
                options.limits = Some(Limits::OverUnder);
                p.tree.new_atom(options)
            })
            .serialize(|tree, id, options| with_options(tree, id, options, "math")),
    );

    // amsmath \leftroot{n} and \uproot{n}, inside the index of \sqrt[...]{...}
    r.define_function(
        &["leftroot", "uproot"],
        "{:value}",
        spacing().if_mode(ParseMode::Math).serialize(|tree, id, _| {
            let a = tree.atom(id);
            let value = a
                .args
                .as_ref()
                .and_then(|x| x.first())
                .and_then(Option::as_ref)
                .and_then(Argument::as_value);
            let text = serialize_latex_value(value).unwrap_or_else(|| "0".into());
            format!("{}{{{text}}}", a.command)
        }),
    );

    // \nobreak (\penalty10000): nothing visible
    r.define_function(&["nobreak"], "", spacing());

    // cancel.sty \cancelto{value}{expression}
    r.define_function(
        &["cancelto"],
        "{:auto}{:auto}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let body = arg_atoms(o.arg(1));
                let value = arg_atoms(o.arg(0));
                mord_with(p, &o, AtomType::Mord, Some(body), Some(value), None)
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
            }),
    );

    // LaTeX's \fbox{...} and \hbox{...} (text-mode content, an \hbox)
    r.define_function(
        &["fbox", "hbox"],
        "{:text}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| hbox(p, o, 0))
            .serialize(|tree, id, options| {
                latex_command(
                    &tree.atom(id).command,
                    &[&body_to_latex(tree, id, &options.with_mode("text"))],
                )
            }),
    );

    // \framebox[width][position]{...}
    r.define_function(
        &["framebox"],
        "[:value][:string]{:text}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| hbox(p, o, 2))
            .serialize(|tree, id, options| with_options(tree, id, options, "text")),
    );

    // tensor.sty \indices{^a_b} (scripts of the atom before it), \tensor[^a_b]{T}{^c_d}
    r.define_function(
        &["indices", "indices*"],
        "",
        Function::new()
            .if_mode(ParseMode::Math)
            .parse(|p| vec![Some(Argument::Atoms(scan_indices(p).unwrap_or_default()))])
            .create_atom(|p, o| {
                let body = arg_atoms(o.arg(0));
                mord_with(p, &o, AtomType::Mord, Some(body), None, None)
            })
            .serialize(|tree, id, options| {
                format!(
                    "{}{{{}}}",
                    tree.atom(id).command,
                    body_to_latex(tree, id, options)
                )
            }),
    );
    r.define_function(&["tensor", "tensor*"], "", tensor());

    // internal to \ce (mhchem writes them; a chem atom keeps its own source): mhchem.sty v4's arrows, the
    // prescripts' \llap in the current style and \mhchem@minispace
    r.define_function(
        &["vtxcearrow"],
        "{:string}{:math}{:math}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let above = arg_atoms(o.arg(1));
                let below = arg_atoms(o.arg(2));
                mord_with(p, &o, AtomType::Mrel, None, Some(above), Some(below))
            })
            .serialize(|tree, id, options| {
                format!(
                    "\\vtxcearrow{{{}}}{{{}}}{{{}}}",
                    arg_str(tree, id, 0),
                    branch_to_latex(tree, id, BranchName::Above, options),
                    branch_to_latex(tree, id, BranchName::Below, options)
                )
            }),
    );
    r.define_function(
        &["vtxcellap"],
        "{:math}",
        Function::new()
            .if_mode(ParseMode::Math)
            .create_atom(|p, o| {
                let body = arg_atoms(o.arg(0));
                mord_with(p, &o, AtomType::Mord, Some(body), None, None)
            }),
    );
    r.define_function(&["vtxceminispace"], "", spacing().if_mode(ParseMode::Math));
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
