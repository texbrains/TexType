//! Mode shifts, groups, delimiters, \left...\right, scripts and limits.
//! Ported from ui/kernel/src/kernel/core/parser.ts (scanModeSet ... parseLimits).

use super::{is_literal, Parser};
use crate::parse::atom::{arg_atoms, AtomId, AtomOptions};
use crate::parse::atoms::{new_error, new_group, new_leftright};
use crate::parse::registry::{get_definition, Definition};
use crate::parse::tokenizer::tokens_to_string;
use crate::parse::types::{AtomType, BranchName, Limits, MathstyleName, ParseMode};

impl Parser {
    /// `\(...\)` or `\[...\]`
    pub fn scan_mode_set(&mut self) -> Option<Vec<AtomId>> {
        let mathstyle = if self.match_token("\\(") {
            MathstyleName::Text
        } else if self.match_token("\\[") {
            MathstyleName::Display
        } else {
            return None;
        };
        self.begin_context(Some(ParseMode::Math), Some(mathstyle), false, false);
        let close = if mathstyle == MathstyleName::Display {
            "\\]"
        } else {
            "\\)"
        };
        let result = self.scan_with(|t| t == close);
        if !self.match_token(close) {
            self.on_error("unbalanced-mode-shift", None);
        }
        self.end_context();
        Some(result)
    }

    /// `$...$` or `$$...$$`
    pub fn scan_mode_shift(&mut self) -> Option<Vec<AtomId>> {
        let fin = if self.match_token("<$>") {
            "<$>"
        } else if self.match_token("<$$>") {
            "<$$>"
        } else {
            return None;
        };
        let mathstyle = if fin == "<$>" {
            MathstyleName::Text
        } else {
            MathstyleName::Display
        };
        self.begin_context(Some(ParseMode::Math), Some(mathstyle), false, false);
        let result = self.scan_with(|t| t == fin);
        if !self.match_token(fin) {
            self.on_error("unbalanced-mode-shift", None);
        }
        self.end_context();
        Some(result)
    }

    /// A `{...}` group: a GroupAtom, or the placeholder it holds alone.
    pub fn scan_group(&mut self) -> Option<AtomId> {
        let initial = self.index;
        if !self.match_token("<{>") {
            return None;
        }
        let body = self.scan_with(|t| t == "<}>");
        if !self.match_token("<}>") {
            self.on_error("unbalanced-braces", None);
        }
        if body.len() == 1 && self.tree.is(body[0], AtomType::Placeholder) {
            return Some(body[0]);
        }
        let mode = self.parse_mode();
        let result = new_group(&mut self.tree, &body, mode);
        self.tree.atom_mut(result).verbatim_latex =
            Some(tokens_to_string(&self.tokens[initial..self.index]));
        Some(result)
    }

    /// A `(...)` after a function, as a pair of fences (smart fences).
    pub fn scan_smart_fence(&mut self) -> Option<AtomId> {
        self.skip_whitespace();
        if !self.match_token("(") {
            return None;
        }
        self.begin_context(None, None, false, false);
        let mut nest = 1;
        while !self.end() && nest != 0 {
            if self.match_token("(") {
                nest += 1;
            }
            if self.match_token(")") {
                nest -= 1;
            }
            if nest != 0 {
                self.parse_expression();
            }
        }
        let body = self.mathlist().clone();
        let result = new_leftright(
            &mut self.tree,
            "",
            &body,
            "(",
            if nest == 0 { ")" } else { "?" },
            None,
        );
        self.end_context();
        Some(result)
    }

    /// A delimiter: `(`, `|`, `\vert`, `\langle`... or None (with an error).
    pub fn scan_delim(&mut self) -> Option<String> {
        self.skip_whitespace();
        let Some(token) = self.peek_owned() else {
            self.on_error("unexpected-end-of-string", None);
            return None;
        };
        if !is_literal(Some(&token)) && !token.starts_with('\\') {
            return None;
        }
        self.next();
        let mode = self.parse_mode();
        let Some(info) = get_definition(&token, ParseMode::Math) else {
            self.on_error("unknown-command", Some(&token));
            return None;
        };
        match &info {
            Definition::Function { def, .. }
                if def
                    .if_mode
                    .is_some_and(|m| !m.as_str().contains(mode.as_str())) =>
            {
                self.on_error("unexpected-delimiter", Some(&token));
                return None;
            }
            Definition::Symbol { def, .. }
                if def.type_ == AtomType::Mopen || def.type_ == AtomType::Mclose =>
            {
                return Some(token);
            }
            _ => {}
        }
        const OTHERS: &[&str] = &[
            ".",
            "?",
            "|",
            "<",
            ">",
            "\\vert",
            "\\Vert",
            "\\|",
            "\\surd",
            "\\uparrow",
            "\\downarrow",
            "\\Uparrow",
            "\\Downarrow",
            "\\updownarrow",
            "\\Updownarrow",
            "\\mid",
            "\\mvert",
            "\\mVert",
            "/",
            "\\backslash",
            "\\arrowvert",
            "\\Arrowvert",
            "\\bracevert",
        ];
        if OTHERS.contains(&token.as_str()) {
            return Some(token);
        }
        self.on_error("unexpected-delimiter", Some(&token));
        None
    }

    /// `\left...\right` (or `\mleft...\mright`); a lone `\right` is an error atom.
    pub fn scan_left_right(&mut self) -> Option<AtomId> {
        if self.match_token("\\right") {
            self.on_error("unbalanced-braces", None);
            return Some(new_error(&mut self.tree, "\\right"));
        }
        if self.match_token("\\mright") {
            self.on_error("unbalanced-braces", None);
            return Some(new_error(&mut self.tree, "\\mright"));
        }
        let close = if self.match_token("\\left") {
            "\\right"
        } else if self.match_token("\\mleft") {
            "\\mright"
        } else {
            return None;
        };
        let Some(left) = self.scan_delim() else {
            self.on_error("unexpected-delimiter", None);
            return Some(new_error(
                &mut self.tree,
                if close == "\\right" {
                    "\\left"
                } else {
                    "\\mleft"
                },
            ));
        };
        self.begin_context(None, None, false, false);
        while !self.end() && !self.match_token(close) {
            self.parse_expression();
        }
        let body = self.mathlist().clone();
        self.end_context();
        let right = self.scan_delim().unwrap_or_else(|| ".".into());
        let variant = if close == "\\right" {
            "left...right"
        } else {
            "mleft...mright"
        };
        let style = self.style();
        Some(new_leftright(
            &mut self.tree,
            variant,
            &body,
            &left,
            &right,
            Some(style),
        ))
    }

    /// `^`, `_` and primes: scripts of the last atom (or of a new SubsupAtom).
    pub fn parse_sup_sub(&mut self) -> bool {
        if self.parse_mode() != ParseMode::Math {
            return false;
        }
        let mut token = self.peek_owned();
        if !matches!(token.as_deref(), Some("^") | Some("_") | Some("'")) {
            return false;
        }
        let target = self.last_subsup_atom();
        while matches!(token.as_deref(), Some("^") | Some("_") | Some("'")) {
            if self.match_token("'") {
                let (command, value) = if self.match_token("'") {
                    ("\\doubleprime", "\u{2032}\u{2032}")
                } else {
                    ("\\prime", "\u{2032}")
                };
                let prime = self.tree.new_atom(AtomOptions {
                    type_: Some(AtomType::Mord),
                    command: Some(command.into()),
                    mode: Some(ParseMode::Math),
                    value: Some(value.into()),
                    ..Default::default()
                });
                self.tree.add_child(target, prime, BranchName::Superscript);
            } else if self.match_token("^") || self.match_token("_") {
                let arg = self.scan_argument("expression");
                let atoms = arg_atoms(arg.as_ref());
                let branch = if token.as_deref() == Some("_") {
                    BranchName::Subscript
                } else {
                    BranchName::Superscript
                };
                self.tree.add_children(target, &atoms, branch);
            }
            token = self.peek_owned();
        }
        true
    }

    /// `\limits`, `\nolimits`, `\displaylimits` after an operator.
    pub fn parse_limits(&mut self) -> bool {
        if self.parse_mode() != ParseMode::Math {
            return false;
        }
        let placement = if self.match_token("\\limits") {
            Limits::OverUnder
        } else if self.match_token("\\nolimits") {
            Limits::Adjacent
        } else if self.match_token("\\displaylimits") {
            Limits::Auto
        } else {
            return false;
        };
        let Some(&op) = self.mathlist().last() else {
            return false;
        };
        let a = self.tree.atom_mut(op);
        a.explicit_subsup_placement = true;
        a.subsup_placement = Some(placement);
        true
    }
}
