//! LaTeX source to tokens, and tokens back to LaTeX. Ported from ui/kernel/src/kernel/core/tokenizer.ts.
//!
//! A token is a string: a character (or grapheme), a command (`\frac`, `\,`), `<space>`, `<{>`, `<}>`, `<$>`,
//! `<$$>`, or a parameter (`#1`, `#?`, `#@`).

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

use super::grapheme::split_graphemes;
use super::js::len16;

/// The values of a macro's parameters (`#1`...`#9`, `#?` for the placeholder), by parameter name.
#[derive(Clone, Debug, Default)]
pub struct MacroArgs(pub HashMap<String, String>);

impl MacroArgs {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }
}

fn is_space_char(s: &str) -> bool {
    matches!(
        s,
        " " | "\u{c}" | "\n" | "\r" | "\t" | "\u{b}" | "\u{2028}" | "\u{2029}"
    )
}

struct Tokenizer {
    obeyspaces: bool,
    s: Vec<String>,
    pos: usize,
}

impl Tokenizer {
    fn end(&self) -> bool {
        self.pos >= self.s.len()
    }

    fn get(&mut self) -> String {
        if self.pos < self.s.len() {
            self.pos += 1;
            self.s[self.pos - 1].clone()
        } else {
            String::new()
        }
    }

    fn peek(&self) -> Option<&str> {
        self.s.get(self.pos).map(String::as_str)
    }

    /// The characters of the rest of the input (what the regular expressions of the original see), read lazily:
    /// joining the whole rest for every token made tokenizing quadratic.
    fn rest_chars(&self) -> impl Iterator<Item = char> + '_ {
        self.s[self.pos.min(self.s.len())..]
            .iter()
            .flat_map(|g| g.chars())
    }

    /// Advance past a match of `len` UTF-16 units (the original adds the match length to its grapheme index).
    fn advance(&mut self, matched: &str) -> String {
        self.pos += len16(matched);
        matched.to_string()
    }

    fn match_spaces(&mut self, many: bool) -> bool {
        let mut matched = String::new();
        for c in self.rest_chars() {
            let mut buf = [0u8; 4];
            if !is_space_char(c.encode_utf8(&mut buf)) {
                break;
            }
            matched.push(c);
            if !many {
                break;
            }
        }
        if matched.is_empty() {
            return false;
        }
        self.advance(&matched);
        true
    }

    fn match_letters(&mut self) -> String {
        let matched: String = self
            .rest_chars()
            .take_while(|c| c.is_ascii_alphabetic() || *c == '*')
            .collect();
        if matched.is_empty() {
            return String::new();
        }
        self.advance(&matched)
    }

    fn match_hex(&mut self) -> String {
        static HEX: OnceLock<Regex> = OnceLock::new();
        let re = HEX.get_or_init(|| {
            Regex::new(r"^(\^(\^(\^(\^[\da-f])?[\da-f])?[\da-f])?[\da-f])?[\da-f]{2}")
                .expect("hex pattern")
        });
        // a match is at most 10 characters long
        let rest: String = self.rest_chars().take(16).collect();
        match re.find(&rest) {
            Some(m) if !m.as_str().is_empty() => {
                let s = m.as_str().to_string();
                self.advance(&s)
            }
            _ => String::new(),
        }
    }

    fn next(&mut self) -> Option<String> {
        if self.end() {
            return None;
        }
        if !self.obeyspaces && self.match_spaces(true) {
            return Some("<space>".into());
        }
        if self.obeyspaces && self.match_spaces(false) {
            return Some("<space>".into());
        }
        let next = self.get();
        match next.as_str() {
            "\\" => {
                if !self.end() {
                    let mut command = self.match_letters();
                    if !command.is_empty() {
                        // spaces after a control word are ignored
                        self.match_spaces(true);
                    } else {
                        command = self.get();
                    }
                    return Some(format!("\\{command}"));
                }
            }
            "{" => return Some("<{>".into()),
            "}" => return Some("<}>".into()),
            "^" => {
                if self.peek() == Some("^") {
                    self.get();
                    let hex = self.match_hex();
                    if !hex.is_empty() {
                        let digits = &hex[hex.rfind('^').map_or(0, |i| i + 1)..];
                        let code = u32::from_str_radix(digits, 16).unwrap_or(0);
                        return Some(char::from_u32(code).map(String::from).unwrap_or_default());
                    }
                }
                return Some(next);
            }
            "#" => {
                if !self.end() {
                    let peek = self.peek().unwrap_or("");
                    let mut is_parameter = false;
                    if peek
                        .chars()
                        .any(|c| c.is_ascii_digit() || c == '?' || c == '@')
                    {
                        is_parameter = true;
                        if self.pos + 1 < self.s.len() {
                            let after = &self.s[self.pos + 1];
                            is_parameter = after.chars().any(|c| !c.is_ascii_alphanumeric());
                        }
                    }
                    if is_parameter {
                        return Some(format!("#{}", self.get()));
                    }
                    return Some("#".into());
                }
            }
            "$" => {
                if self.peek() == Some("$") {
                    self.get();
                    return Some("<$$>".into());
                }
                return Some("<$>".into());
            }
            _ => {}
        }
        Some(next)
    }
}

/// Expand the primitives handled while tokenizing (\relax, \noexpand, \obeyspaces, \bgroup, \egroup, \string,
/// \csname, parameters).
fn expand(lex: &mut Tokenizer, args: Option<&MacroArgs>, depth: usize) -> Vec<String> {
    let mut result = Vec::new();
    let Some(token) = lex.next().filter(|t| !t.is_empty()) else {
        return result;
    };
    match token.as_str() {
        "\\relax" => {}
        "\\noexpand" => {
            if let Some(t) = lex.next().filter(|t| !t.is_empty()) {
                result.push(t);
            }
        }
        "\\obeyspaces" => lex.obeyspaces = true,
        "\\bgroup" => result.push("<{>".into()),
        "\\egroup" => result.push("<}>".into()),
        "\\string" => {
            if let Some(t) = lex.next().filter(|t| !t.is_empty()) {
                if t.starts_with('\\') {
                    for c in t.chars() {
                        result.push(if c == '\\' {
                            "\\backslash".into()
                        } else {
                            c.to_string()
                        });
                    }
                } else if t == "<{>" {
                    result.push("\\{".into());
                } else if t == "<space>" {
                    result.push("~".into());
                } else if t == "<}>" {
                    result.push("\\}".into());
                }
            }
        }
        "\\csname" => {
            let mut command = String::new();
            let mut tokens: Vec<String> = Vec::new();
            let mut token = String::new();
            loop {
                if tokens.is_empty() {
                    match lex.next().filter(|t| !t.is_empty()) {
                        Some(t) => {
                            token = t.clone();
                            tokens = vec![t];
                        }
                        None => {
                            token.clear();
                            tokens.clear();
                        }
                    }
                }
                let mut done = tokens.is_empty();
                if !done && token == "\\endcsname" {
                    done = true;
                    tokens.remove(0);
                }
                if !done {
                    done = token == "<$>"
                        || token == "<$$>"
                        || token == "<{>"
                        || token == "<}>"
                        || (len16(&token) > 1 && token.starts_with('\\'));
                }
                if !done {
                    command.push_str(&tokens.remove(0));
                }
                if done {
                    break;
                }
            }
            if !command.is_empty() {
                result.push(format!("\\{command}"));
            }
            result.extend(tokens);
        }
        "\\endcsname" => {}
        _ if len16(&token) > 1 && token.starts_with('#') => {
            let parameter = &token[1..];
            let value = args
                .and_then(|a| a.get(parameter).or_else(|| a.get("?")))
                .unwrap_or("\\placeholder{}")
                .to_string();
            if depth < 64 {
                result.extend(tokenize_depth(&value, args, depth + 1));
            }
        }
        _ => result.push(token),
    }
    result
}

/// The tokens of a string of LaTeX (comments removed, lines joined with a space).
pub fn tokenize(s: &str, args: Option<&MacroArgs>) -> Vec<String> {
    tokenize_depth(s, args, 0)
}

fn tokenize_depth(s: &str, args: Option<&MacroArgs>, depth: usize) -> Vec<String> {
    if s.is_empty() {
        return Vec::new();
    }
    let mut joined = String::new();
    let mut sep = "";
    for line in s.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        joined.push_str(sep);
        sep = " ";
        joined.push_str(strip_comment(line));
    }
    let mut lex = Tokenizer {
        obeyspaces: false,
        s: split_graphemes(&joined),
        pos: 0,
    };
    let mut result = Vec::new();
    loop {
        result.extend(expand(&mut lex, args, depth));
        if lex.end() {
            break;
        }
    }
    result
}

/// The line up to its first `%` that is not `\%`.
fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && b.get(i + 1) == Some(&b'%') {
            i += 2;
        } else if b[i] == b'%' {
            break;
        } else {
            i += 1;
        }
    }
    &line[..i]
}

/// True if `s` ends with a control word (`\alpha`, `\operatorname*`).
pub fn ends_with_command(s: &str) -> bool {
    let s = s.strip_suffix('*').unwrap_or(s);
    let letters = s
        .bytes()
        .rev()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    letters > 0
        && s.len()
            .checked_sub(letters + 1)
            .and_then(|i| s.as_bytes().get(i))
            == Some(&b'\\')
}

/// True if `s` ends with `\` followed by letters only (no star).
pub fn ends_with_plain_command(s: &str) -> bool {
    let letters = s
        .bytes()
        .rev()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    letters > 0
        && s.len()
            .checked_sub(letters + 1)
            .and_then(|i| s.as_bytes().get(i))
            == Some(&b'\\')
}

fn starts_with_letter_or_star(s: &str) -> bool {
    s.bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'*')
}

/// `^\\[a-zA-Z]+\*?["'][^ ]+$`: a command with an unbraced hex or octal argument.
fn is_command_with_number(s: &str) -> bool {
    let b = s.as_bytes();
    if b.first() != Some(&b'\\') {
        return false;
    }
    let mut i = 1;
    while i < b.len() && b[i].is_ascii_alphabetic() {
        i += 1;
    }
    if i == 1 {
        return false;
    }
    if b.get(i) == Some(&b'*') && matches!(b.get(i + 1), Some(b'"') | Some(b'\'')) {
        i += 1;
    }
    if !matches!(b.get(i), Some(b'"') | Some(b'\'')) {
        return false;
    }
    let rest = &s[i + 1..];
    !rest.is_empty() && !rest.contains(' ')
}

/// Join LaTeX segments, with a space where a command name would otherwise run into the next segment.
pub fn join_latex<S: AsRef<str>>(segments: &[S]) -> String {
    let mut sep = "";
    let mut result = String::new();
    for segment in segments {
        let segment = segment.as_ref();
        if segment.is_empty() {
            continue;
        }
        if !sep.is_empty() && starts_with_letter_or_star(segment) {
            result.push_str(sep);
        }
        result.push_str(segment);
        if is_command_with_number(segment) {
            result.push(' ');
        }
        sep = if ends_with_command(segment) { " " } else { "" };
    }
    result
}

/// A command and its braced arguments.
pub fn latex_command(command: &str, args: &[&str]) -> String {
    if args.is_empty() {
        return command.to_string();
    }
    let mut segments = vec![command.to_string()];
    segments.extend(args.iter().map(|a| format!("{{{a}}}")));
    join_latex(&segments)
}

/// The LaTeX of a list of tokens.
pub fn tokens_to_string<S: AsRef<str>>(tokens: &[S]) -> String {
    let segments: Vec<&str> = tokens
        .iter()
        .map(|t| match t.as_ref() {
            "<space>" => " ",
            "<$$>" => "$$",
            "<$>" => "$",
            "<{>" => "{",
            "<}>" => "}",
            other => other,
        })
        .collect();
    join_latex(&segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens() {
        assert_eq!(tokenize("\\frac 12", None), vec!["\\frac", "1", "2"]);
        assert_eq!(tokenize("x^^41", None), vec!["x", "A"]);
        assert_eq!(tokenize("a % c\nb", None), vec!["a", "<space>", "b"]);
        assert_eq!(tokenize("\\csname alpha\\endcsname", None), vec!["\\alpha"]);
        assert_eq!(tokenize("#1", None), vec!["\\placeholder", "<{>", "<}>"]);
        assert_eq!(join_latex(&["\\alpha", "x"]), "\\alpha x");
    }
}
