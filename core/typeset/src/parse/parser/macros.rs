//! Macros: the package commands (physics, braket, siunitx: read by the registry's package scanner) and macro
//! definitions, expanded into a MacroAtom. Ported from ui/kernel/src/kernel/core/parser.ts (scanMacro) and
//! latex-commands/kernel-physics-matrices.ts.

use std::collections::HashMap;
use std::rc::Rc;

use super::{ParseLatexOptions, Parser};
use crate::parse::atom::AtomId;
use crate::parse::atoms::{new_macro, MacroOptions};
use crate::parse::registry::registry;
use crate::parse::tokenizer::{tokens_to_string, MacroArgs};
use crate::parse::types::ParseMode;

/// The physics package's matrix commands and the environment each wraps its argument in.
pub const KERNEL_PHYSICS_MATRIX_WRAPPERS: &[(&str, &str, &str)] = &[
    ("pmqty", "\\begin{pmatrix}", "\\end{pmatrix}"),
    (
        "Pmqty",
        "\\left\\lgroup\\begin{matrix}",
        "\\end{matrix}\\right\\rgroup",
    ),
    ("bmqty", "\\begin{bmatrix}", "\\end{bmatrix}"),
    ("vmqty", "\\begin{vmatrix}", "\\end{vmatrix}"),
    ("matrixquantity", "\\begin{matrix}", "\\end{matrix}"),
    ("mqty", "\\begin{matrix}", "\\end{matrix}"),
    ("matrixdeterminant", "\\begin{vmatrix}", "\\end{vmatrix}"),
    ("mdet", "\\begin{vmatrix}", "\\end{vmatrix}"),
    (
        "spmqty",
        "\\left(\\begin{smallmatrix}",
        "\\end{smallmatrix}\\right)",
    ),
    (
        "sPmqty",
        "\\left\\lgroup\\begin{smallmatrix}",
        "\\end{smallmatrix}\\right\\rgroup",
    ),
    (
        "sbmqty",
        "\\left[\\begin{smallmatrix}",
        "\\end{smallmatrix}\\right]",
    ),
    (
        "svmqty",
        "\\left\\lvert\\begin{smallmatrix}",
        "\\end{smallmatrix}\\right\\rvert",
    ),
    (
        "smallmatrixquantity",
        "\\begin{smallmatrix}",
        "\\end{smallmatrix}",
    ),
    ("smqty", "\\begin{smallmatrix}", "\\end{smallmatrix}"),
    (
        "smallmatrixdeterminant",
        "\\left\\lvert\\begin{smallmatrix}",
        "\\end{smallmatrix}\\right\\rvert",
    ),
    (
        "smdet",
        "\\left\\lvert\\begin{smallmatrix}",
        "\\end{smallmatrix}\\right\\rvert",
    ),
];

/// Mark the parameters of an unexpanded macro's definition as its slots: each `#n` not after `\` becomes
/// `\kernelmacroarg{n}{#n}`.
fn track_arguments(definition: &str) -> String {
    let chars: Vec<char> = definition.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '#'
            && i + 1 < chars.len()
            && ('1'..='9').contains(&chars[i + 1])
            && (i == 0 || chars[i - 1] != '\\')
        {
            let n = chars[i + 1];
            out += &format!("\\kernelmacroarg{{{n}}}{{#{n}}}");
            i += 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

impl Parser {
    /// A package command or a macro and its arguments, as a MacroAtom; None if `name` is neither.
    pub fn scan_macro(&mut self, name: &str) -> Option<AtomId> {
        if self.parse_mode() == ParseMode::Math {
            if let Some(scanner) = registry().package_scanner {
                if let Some((atom, index)) = scanner(self, name) {
                    self.index = index;
                    return Some(atom);
                }
            }
        }
        let bare = name.get(1..).unwrap_or("");
        if KERNEL_PHYSICS_MATRIX_WRAPPERS
            .iter()
            .any(|(k, _, _)| *k == bare)
            || matches!(name, "\\substack" | "\\qq" | "\\qqtext")
        {
            return None;
        }
        let def = self.context.get_macro(name)?;
        let initial = self.index;
        let mut arg_count = def.args.unwrap_or(0);
        let mut definition = def.def.clone();
        let mut args: HashMap<String, String> = HashMap::new();
        if let Some(p) = self.arg("?") {
            args.insert("?".into(), p);
        }
        let mut i = 1;
        while i <= arg_count {
            if i == arg_count {
                if let Some(without) = &def.def_without_last_argument {
                    let index = self.index;
                    self.skip_whitespace();
                    if self.peek() != Some("<{>") {
                        self.index = index;
                        arg_count -= 1;
                        definition = without.clone();
                        break;
                    }
                }
            }
            // an empty group {} is an (empty) argument too
            let group_start = self.index;
            let mut arg = self.scan_literal_group();
            if arg.is_empty() && self.index == group_start {
                let index = self.index;
                self.scan_expression();
                arg = tokens_to_string(&self.tokens[index..self.index]);
            }
            args.insert(i.to_string(), arg);
            i += 1;
        }
        let expand = def.expand.unwrap_or(false);
        let tracked = if !expand && arg_count > 0 {
            track_arguments(&definition)
        } else {
            definition
        };
        let style = self.ctx().style.clone();
        let options = ParseLatexOptions {
            context: Some(self.context.clone()),
            parse_mode: self.parse_mode(),
            args: Some(Rc::new(MacroArgs(args))),
            mathstyle: self.ctx().mathstyle,
            style: style.clone(),
        };
        let body = self.parse_latex(&tracked, options);
        let macro_args = if initial == self.index {
            None
        } else {
            Some(tokens_to_string(&self.tokens[initial..self.index]))
        };
        Some(new_macro(
            &mut self.tree,
            name,
            MacroOptions {
                expand: def.expand,
                args: macro_args,
                argument_count: Some(if !expand { arg_count } else { 0 }),
                capture_selection: def.capture_selection,
                style,
                body,
                ..Default::default()
            },
        ))
    }
}
