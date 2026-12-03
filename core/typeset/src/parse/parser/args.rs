//! The arguments of commands: required (braced or not) and optional (`[...]`), by argument type.
//! Ported from ui/kernel/src/kernel/core/parser.ts (scanArguments, scanSymbolOrLiteral, scanArgument,
//! scanOptionalArgument).

use super::{is_literal, Parser};
use crate::parse::atom::{AtomId, AtomOptions};
use crate::parse::atoms::new_error;
use crate::parse::js::{parse_float, trim};
use crate::parse::modes::create_atom;
use crate::parse::registry::{get_definition, CreateAtomOptions, Definition};
use crate::parse::types::{Args, Argument, BBoxParameter, Dimension, LatexValue, Param, ParseMode};

const REST_END: &[&str] = &[
    "<}>",
    "&",
    "\\end",
    "\\cr",
    "\\\\",
    "\\tabularnewline",
    "\\right",
];

fn from_cp(cp: u32) -> String {
    char::from_u32(cp).map(String::from).unwrap_or_default()
}

impl Parser {
    /// The arguments of a command's parameters; the first element is the mode of an argument read after the
    /// command (a parameter type ending in `*`).
    pub fn scan_arguments(&mut self, params: &[Param], infix: bool) -> (Option<String>, Args) {
        let mut deferred = None;
        let mut args = Vec::new();
        let start = if infix { 2 } else { 0 };
        for p in params.iter().skip(start) {
            if p.kind == "rest" {
                let atoms = self.scan_rest();
                args.push(Some(Argument::Atoms(atoms)));
            } else if p.is_optional {
                let arg = self.scan_optional_argument(&p.kind);
                args.push(arg);
            } else if let Some(mode) = p.kind.strip_suffix('*') {
                deferred = Some(mode.to_string());
            } else {
                let arg = self.scan_argument(&p.kind);
                args.push(arg);
            }
        }
        (deferred, args)
    }

    /// The rest of the group after a switch (`\bf`): up to the group's end, a cell's or row's end, `\right`, or
    /// the `]` of an optional argument it stands in.
    fn scan_rest(&mut self) -> Vec<AtomId> {
        let bracket = self.in_optional_argument();
        self.scan_with(|t| REST_END.contains(&t) || (bracket && t == "]"))
    }

    /// A symbol or literal as an unbraced argument (`\frac1\alpha`): commands with arguments are not allowed.
    pub fn scan_symbol_or_literal(&mut self) -> Option<Vec<AtomId>> {
        self.expand_inline();
        self.expand_typed();
        let token = self.peek_owned()?;
        self.next();
        if is_literal(Some(&token)) {
            let mode = self.parse_mode();
            let style = self.style();
            return create_atom(&mut self.tree, mode, &token, style).map(|a| vec![a]);
        }
        if let Some(m) = self.scan_macro(&token) {
            return Some(vec![m]);
        }
        if !token.starts_with('\\') {
            return None;
        }
        let mode = self.parse_mode();
        let Some(def) = get_definition(&token, mode) else {
            self.on_error("unknown-command", Some(&token));
            return Some(vec![new_error(&mut self.tree, &token)]);
        };
        let result = match def {
            Definition::Symbol { def, .. } => {
                let mut style = self.style();
                if let Some(v) = def.variant {
                    style.set_str("variant", v);
                }
                Some(self.tree.new_atom(AtomOptions {
                    type_: Some(def.type_),
                    command: Some(token.clone()),
                    style: Some(style),
                    value: Some(from_cp(def.codepoint)),
                    mode: Some(mode),
                    verbatim_latex: Some(token.clone()),
                    ..Default::default()
                }))
            }
            Definition::Function { def, .. } => {
                if def.apply_mode.is_some() || def.apply_style.is_some() || def.infix {
                    self.on_error("invalid-command", Some(&token));
                    return Some(vec![new_error(&mut self.tree, &token)]);
                }
                match &def.create_atom {
                    Some(create) => {
                        let style = self.style();
                        Some(create(
                            self,
                            CreateAtomOptions {
                                command: token.clone(),
                                args: Vec::new(),
                                style,
                                mode,
                            },
                        ))
                    }
                    None => None,
                }
            }
            Definition::Bare { .. } => None,
        };
        result.map(|a| vec![a])
    }

    /// A required argument of a type: 'auto' (the mode), 'math', 'text', 'expression', 'string',
    /// 'balanced-string', 'colspec', 'delim', 'value', 'rest'.
    pub fn scan_argument(&mut self, kind: &str) -> Option<Argument> {
        self.skip_filler();
        self.expand_inline();
        let mode = self.parse_mode();
        let kind = if kind == "auto" { mode.as_str() } else { kind };
        if !self.match_token("<{>") {
            return match kind {
                "string" => Some(Argument::String(self.scan_string())),
                "value" => self.scan_value().map(Argument::Value),
                "delim" => Some(Argument::String(
                    self.scan_delim().unwrap_or_else(|| ".".into()),
                )),
                "expression" => self.scan_expression().map(Argument::Atoms),
                "math" | "text" => {
                    let target = if kind == "math" {
                        ParseMode::Math
                    } else {
                        ParseMode::Text
                    };
                    if target != mode {
                        self.begin_context(Some(target), None, false, false);
                    }
                    let result = self.scan_symbol_or_literal();
                    if target != mode {
                        self.end_context();
                    }
                    result.map(Argument::Atoms)
                }
                "rest" => Some(Argument::Atoms(self.scan_rest())),
                _ => None,
            };
        }
        match kind {
            "text" | "math" | "expression" => {
                let target = if kind == "text" {
                    ParseMode::Text
                } else {
                    ParseMode::Math
                };
                self.begin_context(Some(target), None, false, false);
                loop {
                    let atoms = self.scan();
                    self.mathlist().extend(atoms);
                    if self.match_token("<}>") || self.end() {
                        break;
                    }
                }
                let atoms = self.take_mathlist();
                self.end_context();
                return Some(Argument::Group(atoms));
            }
            "rest" => {
                let atoms = self.scan();
                if !self.match_token("<}>") {
                    self.on_error("unbalanced-braces", None);
                }
                return Some(Argument::Group(atoms));
            }
            _ => {}
        }
        let result = match kind {
            "string" => Some(Argument::String(self.scan_string())),
            "balanced-string" => Some(Argument::String(self.scan_balanced_string())),
            "colspec" => Some(Argument::ColSpec(self.scan_colspec())),
            "value" => self.scan_value().map(Argument::Value),
            _ => None,
        };
        self.skip_until_token("<}>");
        result
    }

    /// An optional argument `[...]` of a type, or None if there is none.
    pub fn scan_optional_argument(&mut self, kind: &str) -> Option<Argument> {
        let mode = self.parse_mode();
        let kind = if kind == "auto" { mode.as_str() } else { kind };
        self.skip_filler();
        if !self.match_token("[") {
            return None;
        }
        let mut result = None;
        while !self.end() && !self.match_token("]") {
            let start = self.index;
            match kind {
                "string" => result = Some(Argument::String(self.scan_string())),
                "value" => result = self.scan_value().map(Argument::Value),
                "colspec" => result = Some(Argument::ColSpec(self.scan_colspec())),
                "bbox" => result = Some(Argument::BBox(self.scan_bbox())),
                "math" => {
                    self.begin_context(Some(ParseMode::Math), None, false, false);
                    self.optional_starts.push(self.index);
                    let atoms = self.scan_with(|t| t == "]");
                    self.optional_starts.pop();
                    self.end_context();
                    result = Some(Argument::Atoms(atoms));
                }
                _ => {}
            }
            // a token the argument's type cannot read is passed over
            if self.index == start && !self.end() && self.peek() != Some("]") {
                self.get();
            }
        }
        result
    }

    /// \bbox's argument: up to three comma-separated parts, a color, a padding and a border.
    fn scan_bbox(&mut self) -> BBoxParameter {
        let mut b = BBoxParameter::default();
        let s = self.scan_string().to_lowercase();
        for element in split_bbox(trim(&s)) {
            if let Some((number, unit)) = padding_of(&element) {
                b.padding = Some(LatexValue::dimension(Dimension::new(
                    parse_float(&number),
                    Some(&unit),
                )));
            } else if let Some(border) = border_of(&element) {
                b.border = Some(border);
            } else {
                b.backgroundcolor = Some(LatexValue::string(&element));
            }
        }
        b
    }
}

/// `^\s*([\d.]+)\s*([a-z]{2})`
fn padding_of(s: &str) -> Option<(String, String)> {
    let s = s.trim_start_matches(crate::parse::js::is_js_space);
    let n = s
        .bytes()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count();
    if n == 0 {
        return None;
    }
    let rest = s[n..].trim_start_matches(crate::parse::js::is_js_space);
    let unit: String = rest.chars().take(2).collect();
    if unit.len() == 2 && unit.bytes().all(|b| b.is_ascii_lowercase()) {
        Some((s[..n].to_string(), unit))
    } else {
        None
    }
}

/// `^\s*border\s*:\s*(.*)`
fn border_of(s: &str) -> Option<String> {
    let s = s.trim_start_matches(crate::parse::js::is_js_space);
    let rest = s
        .strip_prefix("border")?
        .trim_start_matches(crate::parse::js::is_js_space);
    let rest = rest
        .strip_prefix(':')?
        .trim_start_matches(crate::parse::js::is_js_space);
    Some(
        rest.chars()
            .take_while(|c| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
            .collect(),
    )
}

/// Split at commas not inside parentheses: `,(?![^(]*\)(?:(?:[^(]*\)){2})*[^"]*$)`.
fn split_bbox(s: &str) -> Vec<String> {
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
