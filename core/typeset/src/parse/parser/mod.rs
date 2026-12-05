//! The parser: tokens to atoms (a math list in TeX's terms). Ported from ui/kernel/src/kernel/core/parser.ts.
//!
//! The parser owns the tree it builds; a nested parse (a macro's expansion, a command that parses LaTeX of its
//! own) borrows it and gives it back. The parsing contexts (what `{...}` scopes: the math list, style, mode,
//! math style, tabular mode) form a chain as in the original, where a root environment can drop a level.

mod args;
mod commands;
mod delims;
mod environments;
mod macros;
mod scan;

use std::rc::Rc;

use super::atom::{AtomId, Tree};
use super::context::Context;
use super::registry::{get_definition, Definition};
use super::tokenizer::{tokenize, tokens_to_string, MacroArgs};
use super::types::{AtomType, LatexSyntaxError, MathstyleName, ParseMode, Style};
use super::unicode::code_point_to_latex;

/// A literal: a token other than `<space>`, `<{>`, `<}>`, a parameter or a command. (`<$>` and `<$$>` are
/// literals: the original's pattern for them never matches.)
pub fn is_literal(token: Option<&str>) -> bool {
    let Some(t) = token else { return false };
    if t.is_empty() || t == "<space>" || t == "<{>" || t == "<}>" {
        return false;
    }
    let mut chars = t.chars();
    let first = chars.next();
    if first == Some('#') {
        let rest: Vec<char> = chars.collect();
        if rest.len() == 1 && (rest[0].is_ascii_digit() || rest[0] == '?') {
            return false;
        }
        return true;
    }
    if first == Some('\\') {
        let rest: Vec<char> = chars.collect();
        if !rest.is_empty()
            && rest
                .iter()
                .all(|c| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
        {
            return false;
        }
    }
    true
}

/// A parsing context: what a group scopes.
#[derive(Clone, Debug)]
struct ParsingContext {
    parent: Option<usize>,
    mathlist: Vec<AtomId>,
    style: Style,
    parse_mode: ParseMode,
    mathstyle: MathstyleName,
    tabular: bool,
}

/// The options of a parse (parseLatex's options).
#[derive(Clone, Debug)]
pub struct ParseLatexOptions {
    /// None: a fresh default context
    pub context: Option<Context>,
    pub parse_mode: ParseMode,
    pub args: Option<Rc<MacroArgs>>,
    pub mathstyle: MathstyleName,
    pub style: Style,
}

impl Default for ParseLatexOptions {
    fn default() -> Self {
        ParseLatexOptions {
            context: None,
            parse_mode: ParseMode::Math,
            args: None,
            mathstyle: MathstyleName::Display,
            style: Style::new(),
        }
    }
}

/// The parser of one string of LaTeX.
pub struct Parser {
    /// the tree the atoms are made in
    pub tree: Tree,
    pub errors: Vec<LatexSyntaxError>,
    tokens: Vec<String>,
    /// the index of the next token
    pub index: usize,
    args: Option<Rc<MacroArgs>>,
    end_count: usize,
    contexts: Vec<ParsingContext>,
    current: Option<usize>,
    pub context: Context,
    smart_fence: bool,
    /// the index of the first token of each optional argument (`[...]`) being read, innermost last
    optional_starts: Vec<usize>,
}

/// Parse a string of LaTeX into atoms of `tree` (parseLatex).
pub fn parse_latex(tree: Tree, s: &str, options: ParseLatexOptions) -> (Tree, Vec<AtomId>) {
    let (tree, atoms, _) = parse_latex_with_errors(tree, s, options);
    (tree, atoms)
}

/// parse_latex, with the errors met (those of the strings the commands parse included).
pub fn parse_latex_with_errors(
    tree: Tree,
    s: &str,
    options: ParseLatexOptions,
) -> (Tree, Vec<AtomId>, Vec<LatexSyntaxError>) {
    let mut parser = Parser::new(tree, s, options);
    let atoms = parser.parse_all();
    (parser.tree, atoms, parser.errors)
}

impl Parser {
    pub fn new(tree: Tree, s: &str, options: ParseLatexOptions) -> Parser {
        let tokens = tokenize(s, options.args.as_deref());
        let context = match &options.context {
            Some(c) => c.derive(Some(options.mathstyle), Some(&options.style)),
            None => {
                Context::default_context().derive(Some(options.mathstyle), Some(&options.style))
            }
        };
        let smart_fence = context.smart_fence;
        Parser {
            tree,
            errors: Vec::new(),
            tokens,
            index: 0,
            args: options.args,
            end_count: 0,
            contexts: vec![ParsingContext {
                parent: None,
                mathlist: Vec::new(),
                style: options.style,
                parse_mode: options.parse_mode,
                mathstyle: options.mathstyle,
                tabular: false,
            }],
            current: Some(0),
            context,
            smart_fence,
            optional_starts: Vec::new(),
        }
    }

    /// Whether the innermost optional argument being read ends at the next `]` of this group level: a switch's
    /// rest of the group ends there, as TeX reads the argument up to its `]` first.
    pub fn in_optional_argument(&self) -> bool {
        self.optional_starts.last().is_some_and(|&start| {
            let mut depth = 0i32;
            for t in &self.tokens[start.min(self.index)..self.index] {
                match t.as_str() {
                    "<{>" => depth += 1,
                    "<}>" => depth -= 1,
                    _ => {}
                }
            }
            depth == 0
        })
    }

    /// The atoms of the whole input.
    pub fn parse_all(&mut self) -> Vec<AtomId> {
        let mut atoms = Vec::new();
        while !self.end() {
            atoms.extend(self.scan_with(|_| false));
        }
        atoms
    }

    /// Parse another string of LaTeX into this parser's tree (parseLatex called by a command).
    pub fn parse_latex(&mut self, s: &str, options: ParseLatexOptions) -> Vec<AtomId> {
        let tree = std::mem::take(&mut self.tree);
        let (tree, atoms, errors) = parse_latex_with_errors(tree, s, options);
        self.tree = tree;
        self.errors.extend(errors);
        atoms
    }

    /// Parse LaTeX in the current context, mode, math style and style (the `parse` callback the package
    /// commands receive).
    pub fn parse_nested(&mut self, latex: &str) -> Vec<AtomId> {
        let options = ParseLatexOptions {
            context: Some(self.context.clone()),
            parse_mode: self.parse_mode(),
            args: None,
            mathstyle: self.ctx().mathstyle,
            style: self.ctx().style.clone(),
        };
        self.parse_latex(latex, options)
    }

    /// The tokens being parsed.
    pub fn tokens(&self) -> &[String] {
        &self.tokens
    }

    /// The value of a macro parameter of the parse (`#1`, `?`).
    pub fn arg(&self, name: &str) -> Option<String> {
        self.args
            .as_ref()
            .and_then(|a| a.get(name))
            .map(str::to_string)
    }

    fn ctx_index(&mut self) -> usize {
        if self.current.is_none() {
            // (the original fails here: a root environment ended a context too many)
            self.contexts.push(ParsingContext {
                parent: None,
                mathlist: Vec::new(),
                style: Style::new(),
                parse_mode: ParseMode::Math,
                mathstyle: MathstyleName::Display,
                tabular: false,
            });
            self.current = Some(self.contexts.len() - 1);
        }
        self.current.unwrap_or(0)
    }

    fn ctx(&mut self) -> &mut ParsingContext {
        let i = self.ctx_index();
        &mut self.contexts[i]
    }

    /// beginContext: a new context (`mode`, `mathstyle` inherited unless given); `root` replaces the current one.
    pub fn begin_context(
        &mut self,
        mode: Option<ParseMode>,
        mathstyle: Option<MathstyleName>,
        tabular: bool,
        root: bool,
    ) {
        let i = self.ctx_index();
        // (not the whole context: cloning its math list made every group cost the length of the list around it)
        let current = &self.contexts[i];
        let context = if root {
            ParsingContext {
                parent: current.parent,
                mathlist: Vec::new(),
                style: Style::new(),
                parse_mode: mode.unwrap_or(ParseMode::Math),
                mathstyle: mathstyle.unwrap_or(MathstyleName::Display),
                tabular,
            }
        } else {
            ParsingContext {
                parent: Some(i),
                mathlist: Vec::new(),
                style: current.style.clone(),
                parse_mode: mode.unwrap_or(current.parse_mode),
                mathstyle: mathstyle.unwrap_or(current.mathstyle),
                tabular,
            }
        };
        self.contexts.push(context);
        self.current = Some(self.contexts.len() - 1);
    }

    pub fn end_context(&mut self) {
        let i = self.ctx_index();
        self.current = self.contexts[i].parent;
    }

    pub fn on_error(&mut self, code: &str, arg: Option<&str>) {
        let before = tokens_to_string(
            &self.tokens
                [self.index.min(self.tokens.len())..(self.index + 10).min(self.tokens.len())],
        );
        let after = tokens_to_string(
            &self.tokens[self.index.saturating_sub(10).min(self.tokens.len())
                ..self.index.min(self.tokens.len())],
        );
        self.errors.push(LatexSyntaxError {
            code: code.into(),
            arg: arg.map(str::to_string),
            latex: None,
            before,
            after,
        });
    }

    /// The current math list.
    pub fn mathlist(&mut self) -> &mut Vec<AtomId> {
        &mut self.ctx().mathlist
    }

    pub fn take_mathlist(&mut self) -> Vec<AtomId> {
        std::mem::take(&mut self.ctx().mathlist)
    }

    pub fn set_mathlist(&mut self, list: Vec<AtomId>) {
        self.ctx().mathlist = list;
    }

    pub fn parse_mode(&mut self) -> ParseMode {
        self.ctx().parse_mode
    }

    pub fn set_parse_mode(&mut self, mode: ParseMode) {
        self.ctx().parse_mode = mode;
    }

    pub fn mathstyle(&mut self) -> MathstyleName {
        self.ctx().mathstyle
    }

    pub fn tabular_mode(&mut self) -> bool {
        self.ctx().tabular
    }

    /// The current style (a copy).
    pub fn style(&mut self) -> Style {
        self.ctx().style.clone()
    }

    pub fn set_style(&mut self, style: Style) {
        self.ctx().style = style;
    }

    /// True at the end of the tokens (or after 1000 calls without progress).
    pub fn end(&mut self) -> bool {
        self.end_count += 1;
        self.index >= self.tokens.len() || self.end_count > 1000
    }

    pub fn next(&mut self) {
        self.index += 1;
    }

    /// The next token, and advance ('' at the end).
    pub fn get(&mut self) -> String {
        self.end_count = 0;
        if self.index < self.tokens.len() {
            self.index += 1;
            self.tokens[self.index - 1].clone()
        } else {
            String::new()
        }
    }

    /// The source of the tokens from `start` to the current position, which may be past the end (as JavaScript's
    /// `slice`, clamped to the tokens).
    pub fn source_from(&self, start: usize) -> String {
        let end = self.index.min(self.tokens.len());
        tokens_to_string(&self.tokens[start.min(end)..end])
    }

    pub fn peek(&self) -> Option<&str> {
        self.tokens.get(self.index).map(String::as_str)
    }

    pub fn peek_owned(&self) -> Option<String> {
        self.peek().map(str::to_string)
    }

    /// Replace a Unicode character such as ² or ℂ by its LaTeX (math mode).
    pub fn expand_unicode(&mut self) {
        let Some(token) = self.peek_owned() else {
            return;
        };
        if self.parse_mode() != ParseMode::Math {
            return;
        }
        if let Some(latex) = code_point_to_latex(&token) {
            let tokens = tokenize(&latex, None);
            self.tokens.splice(self.index..self.index + 1, tokens);
        }
    }

    /// Replace a run of Unicode superscript (or subscript) characters by one script, as unicode-math reads them
    /// (`x²³` is `x^{23}`, `x₁²` is `x_{1}^{2}`), so that they attach to the atom before them (math mode).
    pub fn expand_unicode_scripts(&mut self) {
        if self.parse_mode() != ParseMode::Math {
            return;
        }
        let script = |t: Option<&String>| -> Option<(char, String)> {
            let mut chars = t?.chars();
            let c = chars.next().filter(|_| chars.next().is_none())?;
            let latex = super::unicode::unicode_to_latex(c as u32)?;
            let mark = latex.chars().next().filter(|m| *m == '^' || *m == '_')?;
            let inner = latex.get(2..latex.len() - 1)?;
            Some((mark, inner.to_string()))
        };
        let Some((mark, first)) = script(self.tokens.get(self.index)) else {
            return;
        };
        let mut inner = first;
        let mut end = self.index + 1;
        while let Some((m, more)) = script(self.tokens.get(end)) {
            if m != mark {
                break;
            }
            inner.push_str(&more);
            end += 1;
        }
        let tokens = tokenize(&format!("{mark}{{{inner}}}"), None);
        self.tokens.splice(self.index..end, tokens);
    }

    /// Replace a typed character whose meaning is a defined command (≔ is `\coloneq`) by the command (math mode).
    pub fn expand_typed(&mut self) {
        if self.parse_mode() != ParseMode::Math {
            return;
        }
        let Some(token) = self.peek_owned() else {
            return;
        };
        let mut chars = token.chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else {
            return;
        };
        if let Some(command) = crate::commands::typed_command(ch) {
            let tokens = tokenize(command, None);
            self.tokens.splice(self.index..self.index + 1, tokens);
        }
    }

    /// Advance past `input` if it is next.
    pub fn match_token(&mut self, input: &str) -> bool {
        if self.peek() == Some(input) {
            self.index += 1;
            return true;
        }
        false
    }

    /// The last atom of the math list that takes scripts, or a new SubsupAtom.
    pub fn last_subsup_atom(&mut self) -> AtomId {
        if let Some(&atom) = self.mathlist().last() {
            let atom = self.script_target(atom);
            if self.tree.is(atom, AtomType::Subsup)
                || self.tree.atom(atom).subsup_placement.is_some()
            {
                return atom;
            }
        }
        let style = self.style();
        let atom = super::atoms::new_subsup(&mut self.tree, Some(style));
        self.mathlist().push(atom);
        atom
    }

    pub fn has_infix_command(&mut self) -> bool {
        let Some(token) = self.peek_owned() else {
            return false;
        };
        if !token.starts_with('\\') {
            return false;
        }
        match get_definition(&token, self.parse_mode()) {
            Some(Definition::Function { def, .. }) => {
                if def
                    .if_mode
                    .is_some_and(|m| !m.as_str().contains(self.parse_mode().as_str()))
                {
                    return false;
                }
                def.infix
            }
            _ => false,
        }
    }

    pub fn match_column_separator(&mut self) -> bool {
        if !self.tabular_mode() || self.peek() != Some("&") {
            return false;
        }
        self.index += 1;
        true
    }

    pub fn match_row_separator(&mut self) -> bool {
        if !self.tabular_mode() {
            return false;
        }
        if !matches!(
            self.peek(),
            Some("\\\\") | Some("\\cr") | Some("\\tabularnewline")
        ) {
            return false;
        }
        self.index += 1;
        true
    }

    /// A placeholder, or the parse of the value given for `#?`.
    pub fn placeholder(&mut self) -> Vec<AtomId> {
        match self.arg("?").filter(|a| !a.is_empty()) {
            None => {
                let mode = self.parse_mode();
                let style = self.style();
                vec![super::atoms::new_placeholder(
                    &mut self.tree,
                    Some(mode),
                    Some(style),
                )]
            }
            Some(a) => {
                let mode = self.parse_mode();
                self.parse_latex(
                    &a,
                    ParseLatexOptions {
                        parse_mode: mode,
                        mathstyle: MathstyleName::Text,
                        ..Default::default()
                    },
                )
            }
        }
    }

    pub fn skip_whitespace(&mut self) {
        while self.match_token("<space>") {}
    }

    pub fn skip_until_token(&mut self, input: &str) {
        while let Some(t) = self.peek() {
            if t == input {
                break;
            }
            self.index += 1;
        }
        if self.peek() == Some(input) {
            self.index += 1;
        }
    }

    pub fn skip_filler(&mut self) {
        while self.match_token("\\relax") || self.match_token("<space>") {}
    }

    /// Parse until `done` says a token ends the sequence (the default: `}`); an infix command (\over) splits it.
    pub fn scan(&mut self) -> Vec<AtomId> {
        self.scan_with(|t| t == "<}>")
    }

    pub fn scan_with(&mut self, done: impl Fn(&str) -> bool) -> Vec<AtomId> {
        self.begin_context(None, None, false, false);
        let mut infix = String::new();
        let mut infix_def = None;
        let mut infix_args: Vec<Option<super::types::Argument>> = Vec::new();
        let mut prefix: Option<Vec<AtomId>> = None;
        loop {
            if self.end() {
                break;
            }
            if done(self.peek().unwrap_or("")) {
                break;
            }
            if infix.is_empty() && self.has_infix_command() {
                infix = self.get();
                infix_def = match get_definition(&infix, ParseMode::Math) {
                    Some(Definition::Function { def, .. }) => Some(def),
                    _ => None,
                };
                if let Some(def) = &infix_def {
                    infix_args = self.scan_arguments(&def.params, def.infix).1;
                }
                prefix = Some(self.take_mathlist());
            } else {
                self.parse_expression();
            }
        }
        let result = if !infix.is_empty() {
            let suffix = self.take_mathlist();
            infix_args.insert(0, Some(super::types::Argument::Atoms(suffix)));
            if let Some(p) = prefix {
                infix_args.insert(0, Some(super::types::Argument::Atoms(p)));
            }
            let style = self.style();
            let mode = self.parse_mode();
            match infix_def.and_then(|d| d.create_atom.clone()) {
                Some(create) => {
                    let options = super::registry::CreateAtomOptions {
                        command: infix,
                        args: infix_args,
                        style,
                        mode,
                    };
                    vec![create(self, options)]
                }
                None => Vec::new(),
            }
        } else {
            self.take_mathlist()
        };
        self.end_context();
        result
    }

    /// One expression: an environment, mode shift, group, \left...\right, scripts, limits, or a symbol or
    /// command with its arguments; its atoms go to the math list. False if nothing was made.
    pub fn parse_expression(&mut self) -> bool {
        let mut result: Option<Vec<AtomId>> = self.scan_environment().map(|a| vec![a]);
        if result.is_none() {
            result = self.scan_mode_shift();
        }
        if result.is_none() {
            result = self.scan_mode_set();
        }
        if result.is_none() {
            result = self.scan_group().map(|a| vec![a]);
        }
        if result.is_none() {
            result = self.scan_left_right().map(|a| vec![a]);
        }
        if result.is_none() {
            self.expand_unicode_scripts();
            if self.parse_sup_sub() {
                return true;
            }
            if self.parse_limits() {
                return true;
            }
            result = self.scan_symbol_command_or_literal();
        }
        match result {
            None => false,
            Some(atoms) => {
                self.mathlist().extend(atoms);
                true
            }
        }
    }

    /// An expression as a list of atoms (scanExpression), or None.
    pub fn scan_expression(&mut self) -> Option<Vec<AtomId>> {
        let saved = self.take_mathlist();
        if self.parse_expression() {
            let result = self.take_mathlist();
            self.set_mathlist(saved);
            return Some(result);
        }
        self.set_mathlist(saved);
        None
    }
}
