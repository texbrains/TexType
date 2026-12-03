//! Environments (`\begin{name}...\end{name}`), column specifications, and the rules and cell wrappers of
//! tabular rows. Ported from ui/kernel/src/kernel/core/parser.ts (scanColspec, scanDelimitedTokens,
//! scanTableMark, scanPositionArgument, scanEnvironment).

use super::Parser;
use crate::commands::kinds::Cell;
use crate::commands::{structure_of, Mode, Structure};
use crate::parse::atom::{AtomId, AtomKind};
use crate::parse::atoms::{new_table_mark, CellWrapper};
use crate::parse::js::{parse_int, trim};
use crate::parse::kinds::environments::create;
use crate::parse::registry::{registry, EnvironmentInput};
use crate::parse::tokenizer::tokens_to_string;
use crate::parse::types::{Argument, ColSpec, ColumnFormat, Dimension, GapValue, ParseMode};

/// The arguments a table rule or cell command reads, from its signature: `[` optional, `(` optional in
/// parentheses, `{` required.
fn table_arguments(signature: &str) -> String {
    crate::commands::args::parse(signature)
        .unwrap_or_default()
        .iter()
        .map(|a| match a.letter {
            "o" => '[',
            "m" => '{',
            _ => '(',
        })
        .collect()
}

const CELL_END: &[&str] = &["<}>", "&", "\\end", "\\cr", "\\\\", "\\tabularnewline"];

fn int_or_one(s: Option<&String>) -> f64 {
    let n = parse_int(s.map_or("", String::as_str), 10);
    if n.is_nan() || n == 0.0 {
        1.0
    } else {
        n
    }
}

impl Parser {
    /// A column specification (`|c|l@{.}r|`, `p{2cm}`, `*{3}{c}`...), with its source as written.
    pub fn scan_colspec(&mut self) -> ColSpec {
        self.skip_whitespace();
        let start = self.index;
        let mut result = Vec::new();
        while !self.end() && !matches!(self.peek(), Some("<}>") | Some("]")) {
            let literal = self.get();
            match literal.as_str() {
                "c" | "r" | "l" => result.push(ColumnFormat::Align(literal.clone())),
                "|" => result.push(ColumnFormat::Separator("solid".into())),
                ":" => result.push(ColumnFormat::Separator("dashed".into())),
                "@" | "!" => {
                    if self.match_token("<{>") {
                        self.begin_context(Some(ParseMode::Math), None, false, false);
                        let atoms = self.scan_with(|t| t == "<}>");
                        result.push(ColumnFormat::Gap(GapValue::Atoms(atoms)));
                        self.end_context();
                    }
                    if !self.match_token("<}>") {
                        self.on_error("unbalanced-braces", None);
                    }
                }
                "p" | "m" | "b" => {
                    self.scan_literal_group();
                    result.push(ColumnFormat::Align("l".into()));
                }
                ">" | "<" => {
                    self.scan_literal_group();
                }
                ";" => {
                    self.scan_literal_group();
                    result.push(ColumnFormat::Separator("dashed".into()));
                }
                "*" => {
                    let n = parse_int(&self.scan_literal_group(), 10);
                    let count = if n.is_nan() { 0 } else { n.max(0.0) as usize };
                    if self.match_token("<{>") {
                        let columns = self.scan_colspec().columns;
                        self.match_token("<}>");
                        for _ in 0..count {
                            result.extend(columns.iter().cloned());
                        }
                    }
                }
                _ => {}
            }
        }
        let source = trim(&tokens_to_string(&self.tokens[start..self.index])).to_string();
        ColSpec {
            columns: result,
            source: Some(source),
        }
    }

    /// A group of tokens as written between `open` and `close`, or None (index unchanged).
    fn scan_delimited_tokens(&mut self, open: &str, close: &str) -> Option<String> {
        self.skip_whitespace();
        if open == "<{>" {
            return if self.peek() == Some("<{>") {
                Some(self.scan_literal_group())
            } else {
                None
            };
        }
        if self.peek() != Some(open) {
            return None;
        }
        let start = self.index;
        self.next();
        let mut depth = 0;
        while !self.end() {
            let token = self.get();
            if token == "<{>" {
                depth += 1;
            } else if token == "<}>" {
                depth -= 1;
            } else if token == close && depth == 0 {
                return Some(
                    trim(&tokens_to_string(&self.tokens[start + 1..self.index - 1])).to_string(),
                );
            }
        }
        self.index = start;
        None
    }

    /// At a row start a rule, at a cell start a cell command (\multicolumn, \multirow, \hdotsfor): a
    /// TableMarkAtom (false, index unchanged, if none follows).
    fn scan_table_mark(&mut self, row_start: bool) -> bool {
        let list = self.mathlist().clone();
        if !list
            .iter()
            .all(|&x| matches!(self.tree.atom(x).kind, AtomKind::TableMark { .. }))
        {
            return false;
        }
        let start = self.index;
        // backing out leaves the parser's count of steps without progress as it was
        let end_count = self.end_count;
        self.skip_whitespace();
        let command = self.get();
        let entry = command
            .strip_prefix('\\')
            .and_then(crate::commands::command);
        let structure = command.strip_prefix('\\').and_then(structure_of);
        let all_rules = list.iter().all(|&x| {
            matches!(
                &self.tree.atom(x).kind,
                AtomKind::TableMark { rule: Some(_), .. }
            )
        });
        let rule = row_start && all_rules && structure == Some(&Structure::TableRule);
        let cell = match structure {
            Some(Structure::Cell(cell)) => Some(*cell),
            _ => None,
        };
        let (Some(entry), true) = (entry, rule || cell.is_some()) else {
            self.index = start;
            self.end_count = end_count;
            return false;
        };
        let pattern = table_arguments(entry.args);
        let mut args: Vec<Option<String>> = Vec::new();
        let mut latex = command.clone();
        for kind in pattern.chars() {
            let close = match kind {
                '[' => "]",
                '(' => ")",
                _ => "<}>",
            };
            let open = if kind == '{' {
                "<{>".to_string()
            } else {
                kind.to_string()
            };
            let arg = self.scan_delimited_tokens(&open, close);
            if arg.is_none() && kind == '{' {
                self.index = start;
                self.end_count = end_count;
                return false;
            }
            if let Some(a) = &arg {
                latex += &if kind == '{' {
                    format!("{{{a}}}")
                } else {
                    format!("{kind}{a}{close}")
                };
            }
            args.push(arg);
        }
        let Some(cell) = cell.filter(|_| !rule) else {
            // a space after an argument stays (arydshln sees it)
            if latex != command && self.peek() == Some("<space>") {
                latex.push(' ');
            }
            let mark = new_table_mark(&mut self.tree, Some(latex), None);
            self.mathlist().push(mark);
            return true;
        };
        let wrapper = match cell {
            Cell::Multicolumn => CellWrapper::Multicolumn {
                columns: int_or_one(args[0].as_ref()),
                spec: args[1].clone().unwrap_or_default(),
            },
            Cell::Hdotsfor => CellWrapper::Hdotsfor {
                columns: int_or_one(args[1].as_ref()),
                spacing: args[0].clone(),
            },
            Cell::Multirow => CellWrapper::Multirow {
                rows: args[1].clone().unwrap_or_default(),
                width: args[3].clone().unwrap_or_default(),
                vpos: args[0].clone(),
                bigstruts: args[2].clone(),
                vmove: args[4].clone(),
            },
        };
        let mark = new_table_mark(&mut self.tree, None, Some(wrapper));
        self.mathlist().push(mark);
        if cell == Cell::Hdotsfor {
            return true;
        }
        // the content: in \multicolumn the cell's mode, in \multirow text
        self.skip_whitespace();
        if !self.match_token("<{>") {
            return true;
        }
        let mode = if cell == Cell::Multirow {
            ParseMode::Text
        } else {
            self.parse_mode()
        };
        self.begin_context(Some(mode), None, false, false);
        self.scan_table_mark(false);
        loop {
            let atoms = self.scan();
            self.mathlist().extend(atoms);
            if self.match_token("<}>") || self.end() {
                break;
            }
        }
        let content = self.take_mathlist();
        self.end_context();
        self.mathlist().extend(content);
        true
    }

    /// An optional `[t]`, `[b]` or `[c]` (else nothing is read).
    fn scan_position_argument(&mut self) -> Option<String> {
        let start = self.index;
        self.skip_whitespace();
        if self.match_token("[") {
            self.skip_whitespace();
            if let Some(letter) = self
                .peek_owned()
                .filter(|l| matches!(l.as_str(), "t" | "b" | "c"))
            {
                self.next();
                self.skip_whitespace();
                if self.match_token("]") {
                    return Some(letter);
                }
            }
        }
        self.index = start;
        None
    }

    /// `\begin{name}...\end{name}`
    pub fn scan_environment(&mut self) -> Option<AtomId> {
        if !self.match_token("\\begin") {
            return None;
        }
        let env_name = match self.scan_argument("string") {
            Some(Argument::String(s)) if !s.is_empty() => s,
            _ => return None,
        };
        let Some(def) = registry().environment(&env_name) else {
            self.on_error("unknown-environment", Some(&env_name));
            return None;
        };
        let mut args = Vec::new();
        for p in &def.params {
            if p.is_optional && p.kind == "position" {
                // amsmath's position [t] / [b] / [c] only; another bracket is the formula's
                args.push(self.scan_position_argument().map(Argument::String));
            } else if p.is_optional {
                let arg = self.scan_optional_argument(&p.kind);
                args.push(arg);
            } else {
                let arg = self.scan_argument(&p.kind);
                let missing = match &arg {
                    None => true,
                    Some(Argument::String(s)) => s.is_empty(),
                    _ => false,
                };
                if missing {
                    self.on_error("missing-argument", Some(&env_name));
                }
                args.push(arg);
            }
        }
        // a tabular's cells are text
        let mode = (def.env.cells == Mode::Text).then_some(ParseMode::Text);
        self.begin_context(mode, None, def.tabular, def.root_only);
        let mut array: Vec<Vec<Vec<AtomId>>> = Vec::new();
        let mut row_gaps: Vec<Dimension> = Vec::new();
        let mut row: Vec<Vec<AtomId>> = Vec::new();
        let mut done = false;
        loop {
            if self.end() {
                self.on_error("unbalanced-environment", Some(&env_name));
                done = true;
            }
            if !done && self.match_token("\\end") {
                if !matches!(self.scan_argument("string"), Some(Argument::String(s)) if s == env_name)
                {
                    self.on_error("unbalanced-environment", Some(&env_name));
                }
                done = true;
            }
            if !done {
                if self.match_column_separator() {
                    row.push(self.take_mathlist());
                } else if self.match_row_separator() {
                    row.push(self.take_mathlist());
                    let mut gap = None;
                    self.skip_whitespace();
                    if self.match_token("[") {
                        gap = self.scan_dimen();
                        self.skip_whitespace();
                        self.match_token("]");
                    }
                    row_gaps.push(gap.unwrap_or(Dimension {
                        dimension: 0.0,
                        unit: None,
                    }));
                    array.push(std::mem::take(&mut row));
                } else if self.scan_table_mark(row.is_empty()) {
                    // a rule or a cell wrapper
                } else {
                    // mathtools' cases* family: the second column is text
                    let text = row.len() == 1 && def.env.text_column();
                    if text {
                        self.begin_context(Some(ParseMode::Text), None, false, false);
                    }
                    let atoms = self.scan_with(|t| CELL_END.contains(&t));
                    if text {
                        self.end_context();
                    }
                    self.mathlist().extend(atoms);
                }
            }
            if done {
                break;
            }
        }
        row.push(self.take_mathlist());
        if !row.is_empty() {
            array.push(row);
        }
        self.end_context();
        if def.root_only {
            self.index = self.tokens.len();
        }
        let max_matrix_cols = self.context.max_matrix_cols;
        let input = EnvironmentInput {
            name: env_name,
            array,
            row_gaps,
            args,
            max_matrix_cols,
        };
        create(self, &def, input)
    }
}
