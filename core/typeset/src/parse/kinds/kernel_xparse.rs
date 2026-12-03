//! xparse-style argument reading for the package commands (physics, braket, bbm, siunitx): the arguments are read
//! from the parser's tokens as text; the command's expansion is LaTeX in which each argument the user can edit
//! is a slot (\kernelmacroarg), and the command's source is kept as a template (MacroAtom.argumentTemplate).
//! Ported from ui/kernel/src/kernel/latex-commands/kernel-xparse.ts.

use std::collections::HashSet;

use crate::parse::atom::TemplatePart;
use crate::parse::tokenizer::tokens_to_string;

/// JavaScript's `\s` as a regex class.
pub(crate) const JS_SPACE: &str = r"[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";

const SPACE: &str = "<space>";

/// `\kernelmacroarg`: the command of a macro's argument slot (the entry of kind Slot).
pub(crate) fn slot_command() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        format!(
            "\\{}",
            crate::commands::name_of(crate::commands::Structure::Slot)
        )
    })
}

/// The parser's tokens and the position of the next one. The tokenizer makes the stars after a command name
/// part of it (`\abs*`): `stars` are those of the command being read, taken by its `s` arguments first.
#[derive(Clone, Copy, Debug)]
pub struct Cursor<'a> {
    pub tokens: &'a [String],
    pub index: usize,
    pub stars: usize,
}

impl Cursor<'_> {
    /// The index of the next token that is not a space (xparse skips spaces before optional arguments).
    fn next_index(&self) -> usize {
        let mut i = self.index;
        while self.tokens.get(i).map(String::as_str) == Some(SPACE) {
            i += 1;
        }
        i
    }

    fn token(&self, i: usize) -> Option<&str> {
        self.tokens.get(i).map(String::as_str)
    }

    /// The next token, spaces skipped (the cursor does not move).
    pub fn peek_token(&self) -> Option<&str> {
        self.token(self.next_index())
    }

    /// xparse `t`/`s`: the token, if it comes next.
    pub fn scan_token(&mut self, token: &str) -> bool {
        let i = self.next_index();
        if self.token(i) != Some(token) {
            return false;
        }
        self.index = i + 1;
        true
    }

    /// xparse `g`: a brace group's text, if a brace group comes next.
    pub fn scan_group(&mut self) -> Option<String> {
        let i = self.next_index();
        if self.token(i) != Some("<{>") {
            return None;
        }
        let mut depth = 0;
        for j in i..self.tokens.len() {
            match self.tokens[j].as_str() {
                "<{>" => depth += 1,
                "<}>" => {
                    depth -= 1;
                    if depth == 0 {
                        self.index = j + 1;
                        return Some(tokens_to_string(&self.tokens[i + 1..j]));
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// xparse `o` / `d<open><close>`: the text between the delimiters, if they come next. Braces are balanced,
    /// and so are nested pairs of different delimiters (`\qty(a(b))`).
    pub fn scan_delimited(&mut self, open: &str, close: &str) -> Option<String> {
        let i = self.next_index();
        if self.token(i) != Some(open) {
            return None;
        }
        let mut braces = 0;
        let mut depth = 0;
        for j in i + 1..self.tokens.len() {
            let t = self.tokens[j].as_str();
            if t == "<{>" {
                braces += 1;
            } else if t == "<}>" {
                if braces == 0 {
                    return None;
                }
                braces -= 1;
            } else if braces == 0 {
                if t == close && depth == 0 {
                    self.index = j + 1;
                    return Some(tokens_to_string(&self.tokens[i + 1..j]));
                }
                if open != close && t == open {
                    depth += 1;
                } else if open != close && t == close {
                    depth -= 1;
                }
            }
        }
        None
    }

    /// xparse `m`: a brace group (true), else the next token (false).
    fn scan_mandatory(&mut self) -> Option<(String, bool)> {
        if let Some(group) = self.scan_group() {
            return Some((group, true));
        }
        let i = self.next_index();
        let t = self.token(i)?;
        if matches!(
            t,
            "<}>"
                | "&"
                | "\\\\"
                | "\\cr"
                | "\\end"
                | "^"
                | "_"
                | "<$>"
                | "<$$>"
                | "\\right"
                | "\\middle"
        ) {
            return None;
        }
        let t = t.to_string();
        self.index = i + 1;
        Some((t, false))
    }
}

/// The arguments of one command as they are read: its source template and the argument texts, and the slots
/// of its expansion.
#[derive(Debug, Default)]
pub struct XArgs {
    pub template: Vec<TemplatePart>,
    pub sources: Vec<String>,
    pub kinds: Vec<String>,
    shown: HashSet<usize>,
}

impl XArgs {
    pub fn literal(&mut self, text: &str) {
        if !text.is_empty() {
            self.template.push(TemplatePart::Text(text.to_string()));
        }
    }

    /// An argument written between `open` and `close` in the source: its number.
    pub fn add(&mut self, open: &str, source: &str, close: &str, kind: &str) -> usize {
        self.sources.push(source.to_string());
        self.kinds.push(kind.to_string());
        let n = self.sources.len();
        self.literal(open);
        self.template.push(TemplatePart::Arg(n));
        self.literal(close);
        n
    }

    pub fn source(&self, n: usize) -> String {
        n.checked_sub(1)
            .and_then(|i| self.sources.get(i))
            .cloned()
            .unwrap_or_default()
    }

    /// An argument in the expansion: its first appearance is its editable slot (drawn as `display`), a repeated
    /// one a copy.
    pub fn slot_as(&mut self, n: usize, display: &str) -> String {
        if !self.shown.insert(n) {
            return format!("{{{display}}}");
        }
        format!("{}{{{n}}}{{{display}}}", slot_command())
    }

    /// The slot drawn as its source, again where it was shown before (a second editable place).
    pub fn slot_again(&mut self, n: usize) -> String {
        self.shown.insert(n);
        format!("{}{{{n}}}{{{}}}", slot_command(), self.source(n))
    }

    /// The slot drawn as its source.
    pub fn slot(&mut self, n: usize) -> String {
        let display = self.source(n);
        self.slot_as(n, &display)
    }

    /// An argument where it is not seen (a phantom): never a slot.
    pub fn copy(&self, n: usize) -> String {
        format!("{{{}}}", self.source(n))
    }

    // xparse argument types

    /// `s`: a star.
    pub fn s(&mut self, c: &mut Cursor) -> bool {
        if c.stars > 0 {
            c.stars -= 1;
            return true;
        }
        if !c.scan_token("*") {
            return false;
        }
        self.literal("*");
        true
    }

    /// `t<token>`
    pub fn t(&mut self, c: &mut Cursor, token: &str) -> bool {
        if !c.scan_token(token) {
            return false;
        }
        self.literal(token);
        true
    }

    /// `m`; missing (a command typed without its argument), an empty one.
    pub fn m(&mut self, c: &mut Cursor) -> usize {
        self.m_kind(c, "")
    }

    pub fn m_kind(&mut self, c: &mut Cursor, kind: &str) -> usize {
        match c.scan_mandatory() {
            None => self.add("", "", "", "bare"),
            Some((text, true)) => self.add("{", &text, "}", kind),
            Some((text, false)) => {
                self.add("", &text, "", if kind.is_empty() { "bare" } else { kind })
            }
        }
    }

    /// `g`
    pub fn g(&mut self, c: &mut Cursor) -> Option<usize> {
        self.g_kind(c, "")
    }

    pub fn g_kind(&mut self, c: &mut Cursor, kind: &str) -> Option<usize> {
        let text = c.scan_group()?;
        Some(self.add("{", &text, "}", kind))
    }

    /// `o`
    pub fn o(&mut self, c: &mut Cursor) -> Option<usize> {
        self.d(c, "[", "]")
    }

    /// `d<open><close>`
    pub fn d(&mut self, c: &mut Cursor, open: &str, close: &str) -> Option<usize> {
        let text = c.scan_delimited(open, close)?;
        Some(self.add(open, &text, close, ""))
    }
}
