//! Macros: the package commands (physics, braket, bbm, siunitx: their entries' package forms,
//! kinds/kernel_packages.rs) and the defined commands (the table's, or the user's), expanded into a MacroAtom.
//! Ported from ui/kernel/src/kernel/core/parser.ts (scanMacro).

use std::collections::HashMap;
use std::rc::Rc;

use super::{ParseLatexOptions, Parser};
use crate::parse::atom::AtomId;
use crate::parse::atoms::{new_macro, MacroOptions};
use crate::parse::kinds::kernel_packages::scan_package_command;
use crate::parse::kinds::kernel_xparse::slot_command;
use crate::parse::tokenizer::{tokenize, tokens_to_string, MacroArgs};
use crate::parse::types::{AtomType, BranchName, MacroDefinition, ParseMode, Style};

/// Mark the parameters of an unexpanded macro's definition as its slots: each `#n` not after `\` becomes
/// `\kernelmacroarg{n}{#n}` (the command of the slot entry).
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
            out += &format!("{}{{{n}}}{{#{n}}}", slot_command());
            i += 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

impl Parser {
    /// The inline definition (`Defined::inline`) of a command name.
    fn inline_macro(&self, name: &str) -> Option<MacroDefinition> {
        self.context.get_macro(name).filter(|d| d.inline)
    }

    /// The atom scripts and limits after `atom` go to: the last atom of an inline definition's body (as if the
    /// body stood in its place), else `atom`.
    pub fn script_target(&self, mut atom: AtomId) -> AtomId {
        while self.tree.is(atom, AtomType::Macro)
            && self.inline_macro(&self.tree.atom(atom).command).is_some()
        {
            match self.tree.branch_atoms(atom, BranchName::Body).last() {
                Some(&last) => atom = last,
                None => break,
            }
        }
        atom
    }

    /// Atoms with each inline definition's macro atom replaced by its body (where atoms are changed one by one,
    /// as an operator name's letters).
    pub fn inline_bodies(&self, atoms: Vec<AtomId>) -> Vec<AtomId> {
        let mut out = Vec::with_capacity(atoms.len());
        for a in atoms {
            let inline = self.tree.is(a, AtomType::Macro)
                && self.inline_macro(&self.tree.atom(a).command).is_some();
            if inline {
                out.extend(self.inline_bodies(self.tree.branch_atoms(a, BranchName::Body)));
            } else {
                out.push(a);
            }
        }
        out
    }

    /// `\name*` read as one token, where `\name` is an inline definition and `\name*` is nothing: the token at
    /// `at` becomes `\name`, followed by `*` (as TeX reads it). The name, if so.
    fn split_inline_star(&mut self, at: usize) -> Option<String> {
        let token = self.tokens.get(at)?;
        let base = token.strip_suffix('*').filter(|b| b.len() > 1)?.to_string();
        if self.context.get_macro(token).is_some() {
            return None;
        }
        self.inline_macro(&base)?;
        self.tokens[at] = base.clone();
        self.tokens.insert(at + 1, "*".into());
        Some(base)
    }

    /// An inline definition's argument from token `at` on, as TeX reads an undelimited argument: after spaces, the
    /// content of a brace group, else one token. With the index after it; None at the end or in an open group.
    /// A command name with a star is read as the name, then `*`.
    fn inline_argument(&mut self, mut at: usize) -> Option<(usize, usize, usize)> {
        while self.tokens.get(at).is_some_and(|t| t == "<space>") {
            at += 1;
        }
        let token = self.tokens.get(at)?;
        if token != "<{>" {
            if let Some(name) = token
                .strip_suffix('*')
                .filter(|n| n.len() > 1 && n.starts_with('\\'))
            {
                self.tokens[at] = name.to_string();
                self.tokens.insert(at + 1, "*".into());
            }
            return Some((at, at + 1, at + 1));
        }
        let mut depth = 0;
        for i in at..self.tokens.len() {
            match self.tokens[i].as_str() {
                "<{>" => depth += 1,
                "<}>" => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((at + 1, i, i + 1));
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Whether a token read as an inline definition's argument is an item by itself (a group, a character that
    /// is no script sign, alignment tab or brace, a symbol, a definition without arguments).
    fn whole_item(&self, from: usize, to: usize, after: usize) -> bool {
        if to != after && to != from + 1 {
            return true;
        }
        let token = self.tokens[from].as_str();
        if !token.starts_with('\\') {
            return !matches!(
                token,
                "<}>" | "<{>" | "_" | "^" | "&" | "<$>" | "<$$>" | "#"
            );
        }
        match crate::commands::lookup(token).map(|c| (c.args, &c.what)) {
            Some((_, crate::commands::What::Symbol(_) | crate::commands::What::Character(_))) => {
                true
            }
            Some((args, crate::commands::What::Defined(_))) => args.is_empty(),
            _ => false,
        }
    }

    /// The inline definition `command` just read, replaced by its body with its arguments put in when an
    /// argument is no item by itself (`\bf\vec{v}`, `\Bbb_1`): what follows is then read with the body, as the
    /// old rewrite did. Whether it was.
    pub fn inline_in_place(&mut self, command: &str) -> bool {
        let Some(at) = self.index.checked_sub(1) else {
            return false;
        };
        if self.tokens.get(at).map(String::as_str) != Some(command) {
            return false;
        }
        let Some(def) = self.inline_macro(command) else {
            // the old rewrite left the star on a body without arguments that ends in a command name
            // (`\dots*` was `\ldots*`, unknown)
            let base = command.strip_suffix('*').and_then(|b| self.inline_macro(b));
            if let Some(def) = base.filter(|d| {
                d.args.unwrap_or(0) == 0 && d.def.ends_with(|c: char| c.is_ascii_alphabetic())
            }) {
                let body = tokenize(&format!("{}*", def.def), None);
                self.tokens.splice(at..at + 1, body);
                self.index = at;
                return true;
            }
            return false;
        };
        match self.inline_arguments(at, &def) {
            Some((args, end, false)) => {
                self.splice_body(at, end, &def, args);
                self.index = at;
                true
            }
            _ => false,
        }
    }

    /// The arguments of the inline definition at token `at`, the token after them, and whether each is an item
    /// by itself; None when one is missing.
    fn inline_arguments(
        &mut self,
        at: usize,
        def: &MacroDefinition,
    ) -> Option<(HashMap<String, String>, usize, bool)> {
        let mut args = HashMap::new();
        let mut end = at + 1;
        let mut whole = true;
        for i in 1..=def.args.unwrap_or(0) {
            let (from, to, after) = self.inline_argument(end)?;
            whole &= self.whole_item(from, to, after);
            args.insert(i.to_string(), tokens_to_string(&self.tokens[from..to]));
            end = after;
        }
        Some((args, end, whole))
    }

    /// The tokens from `at` to `end` replaced by the definition's body with its arguments put in.
    fn splice_body(
        &mut self,
        at: usize,
        end: usize,
        def: &MacroDefinition,
        args: HashMap<String, String>,
    ) {
        let body = tokenize(&def.def, Some(&MacroArgs(args)));
        self.tokens.splice(at..end, body);
    }

    /// Where an argument is read (a delimiter, an unbraced argument), an inline definition at the next token is
    /// replaced by its body with its arguments put in, as TeX expands it there; again while one follows.
    pub fn expand_inline(&mut self) {
        for _ in 0..16 {
            let mut at = self.index;
            while self.tokens.get(at).is_some_and(|t| t == "<space>") {
                at += 1;
            }
            let Some(token) = self.tokens.get(at).cloned() else {
                return;
            };
            let def = match self.inline_macro(&token) {
                Some(def) => def,
                None => match self.split_inline_star(at) {
                    Some(name) => self.inline_macro(&name).expect("inline"),
                    None => return,
                },
            };
            let Some((args, end, _)) = self.inline_arguments(at, &def) else {
                return;
            };
            self.splice_body(at, end, &def, args);
        }
    }

    /// A package command or a macro and its arguments, as a MacroAtom; None if `name` is neither.
    pub fn scan_macro(&mut self, name: &str) -> Option<AtomId> {
        if self.parse_mode() == ParseMode::Math {
            if let Some((atom, index)) = scan_package_command(self, name) {
                self.index = index;
                return Some(atom);
            }
        }
        let split;
        let mut name = name;
        if self.context.get_macro(name).is_none() {
            // `\name*` of an inline definition: the name, then `*`
            let at = self.index.checked_sub(1)?;
            if self.tokens.get(at).map(String::as_str) != Some(name) {
                return None;
            }
            split = self.split_inline_star(at)?;
            name = &split;
        }
        let def = self.context.get_macro(name)?;
        let initial = self.index;
        let mut arg_count = def.args.unwrap_or(0);
        let mut definition = def.def.clone();
        let mut args: HashMap<String, String> = HashMap::new();
        if let Some(p) = self.arg("?") {
            args.insert("?".into(), p);
        }
        if def.inline {
            // as TeX reads undelimited arguments; a closing brace ends them (an empty argument)
            for i in 1..=arg_count {
                let found = self
                    .inline_argument(self.index)
                    .filter(|&(from, to, after)| to != after || self.tokens[from] != "<}>");
                let text = match found {
                    Some((from, to, after)) => {
                        self.index = after;
                        tokens_to_string(&self.tokens[from..to])
                    }
                    None => String::new(),
                };
                args.insert(i.to_string(), text);
            }
            arg_count = 0;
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
                arg = self.source_from(index);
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
        // an inline definition's body carries the style; the macro atom adds none of its own
        let atom_style = if def.inline {
            Style::default()
        } else {
            style.clone()
        };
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
            Some(self.source_from(initial))
        };
        Some(new_macro(
            &mut self.tree,
            name,
            MacroOptions {
                expand: def.expand,
                args: macro_args,
                argument_count: Some(if !expand { arg_count } else { 0 }),
                capture_selection: def.capture_selection,
                style: atom_style,
                body,
                ..Default::default()
            },
        ))
    }
}
