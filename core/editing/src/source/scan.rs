//! Reading LaTeX source as text (ui/editor/src/clipboard/latexScan.ts): escapes, environment tokens, brace groups,
//! rows split at `\\`, a command's end and a whole math atom with its arguments. Indices are byte offsets.

use typeset::commands::kinds::Fraction;
use typeset::commands::{self, Structure};

/// Whether the character at `index` follows an odd number of backslashes.
pub fn escaped(s: &str, index: usize) -> bool {
    s.as_bytes()[..index]
        .iter()
        .rev()
        .take_while(|&&b| b == b'\\')
        .count()
        % 2
        == 1
}

/// LaTeX without the white space round it. A control space (`\ `, what the space key types; `\` before a line break)
/// ends in white space of its own, which stays: cut there, the formula would end in a lone `\` (Word drew it as ∖).
pub fn trim_latex(latex: &str) -> &str {
    trim_latex_end(latex.trim_start())
}

/// LaTeX without the white space after it; a control space at the end keeps its space (`trim_latex`).
pub fn trim_latex_end(latex: &str) -> &str {
    let trimmed = latex.trim_end();
    match latex[trimmed.len()..].chars().next() {
        Some(space) if trimmed.ends_with('\\') && !escaped(trimmed, trimmed.len() - 1) => {
            &latex[..trimmed.len() + space.len_utf8()]
        }
        _ => trimmed,
    }
}

pub fn wrap_environment(name: &str, body: &str) -> String {
    format!("\\begin{{{name}}}\n{body}\n\\end{{{name}}}")
}

/// `\begin{name}` or `\end{name}` at `index`: whether it begins, the name, where the token ends.
pub struct EnvironmentToken<'a> {
    pub begin: bool,
    pub name: &'a str,
    pub end: usize,
}

/// The environment token starting at `index` (`\begin {name}` with spaces allowed, a name of letters and a star).
pub fn environment_token(s: &str, index: usize) -> Option<EnvironmentToken<'_>> {
    if s.as_bytes().get(index) != Some(&b'\\') || escaped(s, index) {
        return None;
    }
    let rest = &s[index + 1..];
    let (begin, after) = if let Some(a) = rest.strip_prefix("begin") {
        (true, a)
    } else if let Some(a) = rest.strip_prefix("end") {
        (false, a)
    } else {
        return None;
    };
    let after_ws = after.trim_start();
    let inner = after_ws.strip_prefix('{')?.trim_start();
    let letters = inner.bytes().take_while(u8::is_ascii_alphabetic).count();
    if letters == 0 {
        return None;
    }
    let star = usize::from(inner.as_bytes().get(letters) == Some(&b'*'));
    let name = &inner[..letters + star];
    let close = inner[letters + star..].trim_start().strip_prefix('}')?;
    Some(EnvironmentToken {
        begin,
        name,
        end: s.len() - close.len(),
    })
}

/// The open environments after a token (an end closes the innermost of its name).
pub fn update_environments<'a>(stack: &mut Vec<&'a str>, token: &EnvironmentToken<'a>) {
    if token.begin {
        stack.push(token.name);
    } else if let Some(i) = stack.iter().rposition(|&n| n == token.name) {
        stack.remove(i);
    }
}

/// The end (after the closing character) of the group opening at `open`; a comment runs to its line's end.
pub fn group_end(s: &str, open: usize, opening: u8, closing: u8) -> Option<usize> {
    let b = s.as_bytes();
    if b.get(open) != Some(&opening) {
        return None;
    }
    let mut depth = 0i32;
    let mut i = open;
    while i < b.len() {
        if b[i] == b'%' && !escaped(s, i) {
            i += s[i..].find('\n')? + 1;
            continue;
        }
        if b[i] == opening && !escaped(s, i) {
            depth += 1;
        } else if b[i] == closing && !escaped(s, i) {
            depth -= 1;
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}

/// The rows of an environment's body, split at `\\` outside braces and inner environments (an optional `[skip]`
/// after it dropped), each trimmed; empty rows dropped.
pub fn split_rows(body: &str) -> Vec<String> {
    let b = body.as_bytes();
    let mut rows = Vec::new();
    let mut current = String::new();
    let mut braces = 0usize;
    let mut environments: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if let Some(token) = environment_token(body, i) {
            current.push_str(&body[i..token.end]);
            i = token.end;
            update_environments(&mut environments, &token);
            continue;
        }
        let c = b[i];
        if c == b'%' && !escaped(body, i) {
            match body[i..].find('\n') {
                Some(n) => {
                    current.push_str(&body[i..i + n + 1]);
                    i += n + 1;
                    continue;
                }
                None => {
                    current.push_str(&body[i..]);
                    break;
                }
            }
        }
        if c == b'{' && !escaped(body, i) {
            braces += 1;
        } else if c == b'}' && !escaped(body, i) {
            braces = braces.saturating_sub(1);
        }
        if c == b'\\' && b.get(i + 1) == Some(&b'\\') && braces == 0 && environments.is_empty() {
            rows.push(trim_latex(&current).to_string());
            current.clear();
            let mut cursor = i + 2;
            while b.get(cursor).is_some_and(u8::is_ascii_whitespace) {
                cursor += 1;
            }
            if b.get(cursor) == Some(&b'[') {
                if let Some(close) = body[cursor + 1..].find(']') {
                    cursor += close + 2;
                }
            }
            while b.get(cursor).is_some_and(u8::is_ascii_whitespace) {
                cursor += 1;
            }
            i = cursor;
            continue;
        }
        let ch = body[i..].chars().next().expect("a character");
        current.push(ch);
        i += ch.len_utf8();
    }
    if !current.trim().is_empty() || rows.is_empty() {
        rows.push(trim_latex(&current).to_string());
    }
    rows.retain(|r| !r.is_empty());
    rows
}

pub fn skip_whitespace(s: &str, start: usize) -> usize {
    start
        + s[start..]
            .bytes()
            .take_while(u8::is_ascii_whitespace)
            .count()
}

/// The end of the command starting at `start` (a name of letters, or one other character).
pub fn command_end(s: &str, start: usize) -> usize {
    let b = s.as_bytes();
    if b.get(start) != Some(&b'\\') {
        return start;
    }
    let letters = b[start + 1..]
        .iter()
        .take_while(|c| c.is_ascii_alphabetic())
        .count();
    if letters > 0 {
        return start + 1 + letters;
    }
    match s[start + 1..].chars().next() {
        Some(c) => start + 1 + c.len_utf8(),
        None => s.len(),
    }
}

/// How many required arguments a command takes (the command table's `m` arguments; an infix fraction's parts are
/// around it, not after it).
pub fn required_arguments(name: &str) -> usize {
    let Some(c) = commands::lookup(&format!("\\{name}")) else {
        return 0;
    };
    if matches!(
        c.what,
        commands::What::Structure(Structure::Fraction(
            Fraction::Infix { .. } | Fraction::InfixDelims { .. } | Fraction::Above { .. }
        ))
    ) {
        return 0;
    }
    commands::args::parse(c.args)
        .map(|args| {
            args.iter()
                .filter(|a| a.letter == "m" && !a.optional)
                .count()
        })
        .unwrap_or(0)
}

/// The end of the whole math atom at `start`: a group, a character, or a command with its required arguments (and
/// `\sqrt`'s optional index, `\operatorname*`'s star); None where there is none or it is cut off.
pub fn atom_end(s: &str, start: usize, depth: usize) -> Option<usize> {
    let b = s.as_bytes();
    let i = skip_whitespace(s, start);
    if depth > 100 || i >= b.len() || b[i] == b'}' {
        return None;
    }
    if b[i] == b'{' {
        return group_end(s, i, b'{', b'}');
    }
    if b[i] != b'\\' {
        return Some(i + s[i..].chars().next().expect("a character").len_utf8());
    }
    let mut cursor = command_end(s, i);
    let name = &s[i + 1..cursor];
    let count = required_arguments(name);
    if count == 0 {
        return Some(cursor);
    }
    cursor = skip_whitespace(s, cursor);
    if name == "operatorname" && b.get(cursor) == Some(&b'*') {
        cursor += 1;
    }
    cursor = skip_whitespace(s, cursor);
    if name == "sqrt" && b.get(cursor) == Some(&b'[') {
        cursor = group_end(s, cursor, b'[', b']')?;
    }
    for _ in 0..count {
        cursor = atom_end(s, cursor, depth + 1)?;
    }
    Some(cursor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_split_at_top_level_line_breaks() {
        assert_eq!(
            split_rows("a&=b\\\\[2pt] c&=\\begin{matrix}1\\\\2\\end{matrix}\\\\"),
            ["a&=b", "c&=\\begin{matrix}1\\\\2\\end{matrix}"]
        );
        assert_eq!(split_rows("{a\\\\b}"), ["{a\\\\b}"]);
    }

    #[test]
    fn an_atom_ends_after_its_arguments() {
        let s = "\\frac{a}{b}c";
        assert_eq!(atom_end(s, 0, 0), Some(11));
        assert_eq!(atom_end("\\sqrt[3]{x}y", 0, 0), Some(11));
        assert_eq!(atom_end("\\alpha b", 0, 0), Some(6));
        assert_eq!(atom_end("\\over b", 0, 0), Some(5));
    }

    #[test]
    fn a_trim_keeps_a_control_space_whole() {
        assert_eq!(trim_latex("  a\\ \n "), "a\\ ");
        assert_eq!(trim_latex("a\\\\  "), "a\\\\");
        assert_eq!(trim_latex("a \\, "), "a \\,");
        assert_eq!(trim_latex("\\\u{3000}"), "\\\u{3000}");
        assert_eq!(trim_latex("  "), "");
        assert_eq!(split_rows("a\\ \\\\b\\ "), ["a\\ ", "b\\ "]);
    }

    #[test]
    fn environment_tokens_allow_spaces() {
        let t = environment_token("\\begin {aligned*} x", 0).expect("a token");
        assert!(t.begin);
        assert_eq!((t.name, t.end), ("aligned*", 17));
        assert!(environment_token("\\\\begin{a}", 1).is_none());
    }
}
