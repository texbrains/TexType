//! tensor.sty's indices and tensors, mhchem's \ce and \pu, and the commands \ce writes. Ported from
//! ui/kernel/src/kernel/latex-commands/kernel-commands.ts and mhchem.ts.

use super::{arg_str, atom_arg};
use crate::parse::atom::{arg_atoms, AtomId, AtomOptions};
use crate::parse::atoms::{new_chem, new_subsup};
use crate::parse::parser::{ParseLatexOptions, Parser};
use crate::parse::registry::{CreateAtomOptions, Function};
use crate::parse::serialize::{body_to_latex, branch_to_latex};
use crate::parse::types::{Argument, AtomType, BranchName};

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

/// An atom of a type with a body and its above and below branches.
fn mord_with(
    p: &mut Parser,
    o: &CreateAtomOptions,
    type_: AtomType,
    body: Option<Vec<AtomId>>,
    above: Option<Vec<AtomId>>,
    below: Option<Vec<AtomId>>,
) -> AtomId {
    let atom = p.tree.new_atom(AtomOptions {
        type_: Some(type_),
        body,
        ..super::atom_options(o)
    });
    if let Some(a) = above {
        p.tree.set_children(atom, Some(&a), BranchName::Above);
    }
    if let Some(b) = below {
        p.tree.set_children(atom, Some(&b), BranchName::Below);
    }
    atom
}

/// `\indices{^a_b}`: scripts of the atom before it.
pub(super) fn indices() -> Function {
    Function::new()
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
        })
}

/// `\tensor[^a_b]{T}{^c_d}`
pub(super) fn tensor() -> Function {
    Function::new()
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

/// `\ce` and `\pu` (`units`): a ChemAtom over the TeX that mhchem writes for the argument (crate::mhchem).
pub(super) fn chemistry(units: bool) -> Function {
    Function::new().create_atom(move |p, o| {
        let arg = arg_str(&o, 0).unwrap_or("").to_string();
        // The original throws mhchem's error out of the whole parse; here the formula keeps an empty chemical
        // atom and the parser records the error.
        let tex = match crate::mhchem::try_to_tex(&arg, units) {
            Ok(tex) => tex,
            Err(e) => {
                p.on_error("mhchem", Some(e.0));
                String::new()
            }
        };
        let body = p.parse_latex(&tex, ParseLatexOptions::default());
        new_chem(&mut p.tree, &o.command, &arg, body)
    })
}

/// mhchem.sty v4's arrows inside \ce: kind, label above, label below.
pub(super) fn chem_arrow() -> Function {
    Function::new()
        .create_atom(|p, o| {
            let above = arg_atoms(o.arg(1));
            let below = arg_atoms(o.arg(2));
            mord_with(p, &o, AtomType::Mrel, None, Some(above), Some(below))
        })
        .serialize(|tree, id, options| {
            format!(
                "\\vtxcearrow{{{}}}{{{}}}{{{}}}",
                atom_arg(tree, id, 0)
                    .and_then(Argument::as_str)
                    .unwrap_or(""),
                branch_to_latex(tree, id, BranchName::Above, options),
                branch_to_latex(tree, id, BranchName::Below, options)
            )
        })
}

/// The prescripts' \llap inside \ce, in the current style.
pub(super) fn chem_lap() -> Function {
    Function::new().create_atom(|p, o| {
        let body = arg_atoms(o.arg(0));
        mord_with(p, &o, AtomType::Mord, Some(body), None, None)
    })
}
