//! A formula of the LaTeX source being typed (latexDraftCheck.ts): whether it is complete, and a completed copy for
//! the preview while it is not. Complete: its groups, environments and \left/\right pairs closed, no script and no
//! command left without its arguments, and the engine draws it (an unknown command is the engine's error).

use super::scan::{
    command_end, environment_token, escaped, group_end, skip_whitespace, trim_latex_end,
};
use typeset::render::{layout_view, EngineSvgOptions};

/// Why a draft is not complete (today's error codes).
pub type DraftError = &'static str;

/// The index after a comment (a % not escaped, to its line's end), or None at the source's end.
fn after_comment(s: &str, i: usize) -> Option<usize> {
    s[i..].find('\n').map(|n| i + n)
}

fn balanced_groups(s: &str) -> bool {
    let b = s.as_bytes();
    let mut depth = 0i32;
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && !escaped(s, i) {
            match after_comment(s, i) {
                Some(end) => i = end,
                None => break,
            }
        } else if !escaped(s, i) {
            if b[i] == b'{' {
                depth += 1;
            } else if b[i] == b'}' {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
            }
        }
        i += 1;
    }
    depth == 0
}

/// The environments still open at the end (None: an \end closes one that is not innermost).
fn open_environments(s: &str) -> Option<Vec<&str>> {
    let mut stack = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if s.as_bytes()[i] == b'%' && !escaped(s, i) {
            match after_comment(s, i) {
                Some(end) => {
                    i = end + 1;
                    continue;
                }
                None => break,
            }
        }
        if let Some(t) = environment_token(s, i) {
            if t.begin {
                stack.push(t.name);
            } else if stack.last() == Some(&t.name) {
                stack.pop();
            } else {
                return None;
            }
            i = t.end;
            continue;
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
    Some(stack)
}

/// \left and \right: how many \left stay open (None: a \right without its \left).
fn open_lefts(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, _) in s.match_indices('\\') {
        if escaped(s, i) {
            continue;
        }
        let word = &s[i + 1..command_end(s, i)];
        match word {
            "left" => depth += 1,
            "right" => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    Some(depth)
}

/// A script sign at the end with nothing after it.
fn trailing_script(s: &str) -> Option<usize> {
    let t = trim_latex_end(s);
    let last = t.len().checked_sub(1)?;
    let b = t.as_bytes()[last];
    ((b == b'_' || b == b'^') && !escaped(t, last)).then_some(last)
}

/// How many required arguments a command takes (the table's), its arguments read from `cursor`; None where they are
/// cut off.
fn arguments_end(s: &str, name: &str, mut cursor: usize) -> Result<usize, usize> {
    let count = super::scan::required_arguments(name);
    let b = s.as_bytes();
    cursor = skip_whitespace(s, cursor);
    if b.get(cursor) == Some(&b'*') {
        cursor = skip_whitespace(s, cursor + 1);
    }
    if name == "sqrt" && b.get(cursor) == Some(&b'[') {
        cursor = group_end(s, cursor, b'[', b']').ok_or(cursor)?;
    }
    for _ in 0..count {
        let i = skip_whitespace(s, cursor);
        cursor = match b.get(i) {
            None | Some(b'}') => return Err(i),
            Some(b'{') => group_end(s, i, b'{', b'}').ok_or(i)?,
            Some(b'\\') => command_end(s, i),
            Some(_) => i + s[i..].chars().next().map_or(1, char::len_utf8),
        };
    }
    Ok(cursor)
}

fn complete_arguments(s: &str) -> bool {
    for (i, _) in s.match_indices('\\') {
        if escaped(s, i) || in_comment(s, i) {
            continue;
        }
        let end = command_end(s, i);
        if arguments_end(s, &s[i + 1..end], end).is_err() {
            return false;
        }
    }
    true
}

/// Whether an index is in a comment (after a % not escaped on its line).
fn in_comment(s: &str, at: usize) -> bool {
    let start = s[..at].rfind('\n').map_or(0, |n| n + 1);
    s[start..at]
        .char_indices()
        .any(|(i, c)| c == '%' && !escaped(s, start + i))
}

/// Why the formula is not complete, or None.
pub fn validate(latex: &str) -> Option<DraftError> {
    if latex.trim().is_empty() {
        return None;
    }
    let t = trim_latex_end(latex);
    let begin = regex::Regex::new(r"\\begin\s*(\{\s*\})?$").expect("a pattern");
    if (t.ends_with('\\') && !escaped(t, t.len() - 1)) || begin.is_match(t) {
        return Some("incomplete-environment-command");
    }
    if !balanced_groups(latex) {
        return Some("unbalanced-group");
    }
    if open_environments(latex).is_none_or(|open| !open.is_empty()) {
        return Some("incomplete-environment");
    }
    if open_lefts(latex) != Some(0) {
        return Some("incomplete-delimiter");
    }
    if trailing_script(latex).is_some() {
        return Some("incomplete-script");
    }
    if !complete_arguments(latex) {
        return Some("incomplete-command-arguments");
    }
    if layout_view(latex, &EngineSvgOptions::default()).is_err() {
        return Some("unknown-command");
    }
    None
}

/// \begin{array} with its column specification cut off or missing: a usable one.
fn complete_array(source: &str) -> String {
    let token = "\\begin{array}";
    let mut s = source.to_string();
    let mut cursor = 0;
    while let Some(found) = s[cursor..].find(token) {
        let token_end = cursor + found + token.len();
        let start = skip_whitespace(&s, token_end);
        if s.as_bytes().get(start) != Some(&b'{') {
            s.insert_str(token_end, "{c}");
            cursor = token_end + 3;
            continue;
        }
        if let Some(end) = group_end(&s, start, b'{', b'}') {
            cursor = end;
            continue;
        }
        let partial = &s[start + 1..];
        let letters = partial
            .bytes()
            .take_while(|b| matches!(b, b'l' | b'c' | b'r'))
            .count();
        let spec = if letters == 0 {
            "c".to_string()
        } else {
            partial[..letters].to_string()
        };
        let tail = s[start + 1 + letters..].to_string();
        s = format!("{}{{{spec}}}{tail}", &s[..start]);
        cursor = start + spec.len() + 2;
    }
    // an array with nothing in it gets an empty slot
    let empty = regex::Regex::new(r"(\\begin\{array\}\s*\{[^{}]*\})(\s*)(\\end\{array\})")
        .expect("a pattern");
    empty.replace_all(&s, "$1$2\\placeholder{}$3").into_owned()
}

/// Groups left open closed (an empty one gets an empty slot).
fn complete_groups(s: &str) -> String {
    let b = s.as_bytes();
    let mut stack: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && !escaped(s, i) {
            match after_comment(s, i) {
                Some(end) => {
                    i = end + 1;
                    continue;
                }
                None => break,
            }
        }
        if !escaped(s, i) {
            match b[i] {
                b'{' => {
                    if let Some(top) = stack.last_mut() {
                        *top = true;
                    }
                    stack.push(false);
                }
                b'}' => {
                    if stack.pop().is_none() {
                        return s.to_string();
                    }
                }
                c if !c.is_ascii_whitespace() => {
                    if let Some(top) = stack.last_mut() {
                        *top = true;
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    let mut out = s.to_string();
    for has_content in stack.into_iter().rev() {
        if !has_content {
            out.push_str("\\placeholder{}");
        }
        out.push('}');
    }
    out
}

/// Commands without their arguments given empty slots (\sqrt's index closed).
fn complete_arguments_preview(source: &str) -> String {
    let mut s = source.to_string();
    let mut i = 0;
    while i < s.len() {
        if s.as_bytes()[i] == b'%' && !escaped(&s, i) {
            match after_comment(&s, i) {
                Some(end) => {
                    i = end + 1;
                    continue;
                }
                None => break,
            }
        }
        if s.as_bytes()[i] != b'\\' || escaped(&s, i) {
            i += 1;
            continue;
        }
        let end = command_end(&s, i);
        let name = s[i + 1..end].to_string();
        let count = super::scan::required_arguments(&name);
        if count > 0 {
            let mut cursor = skip_whitespace(&s, end);
            if s.as_bytes().get(cursor) == Some(&b'*') {
                cursor = skip_whitespace(&s, cursor + 1);
            }
            if name == "sqrt" && s.as_bytes().get(cursor) == Some(&b'[') {
                match group_end(&s, cursor, b'[', b']') {
                    Some(e) => cursor = e,
                    None => {
                        s.push(']');
                        cursor = s.len();
                    }
                }
            }
            for argument in 0..count {
                let at = skip_whitespace(&s, cursor);
                let next = match s.as_bytes().get(at) {
                    None | Some(b'}') => None,
                    Some(b'{') => group_end(&s, at, b'{', b'}'),
                    Some(b'\\') => Some(command_end(&s, at)),
                    Some(_) => Some(at + s[at..].chars().next().map_or(1, char::len_utf8)),
                };
                match next {
                    Some(n) => cursor = n,
                    None => {
                        let slots = "{\\placeholder{}}".repeat(count - argument);
                        s.insert_str(at, &slots);
                        break;
                    }
                }
            }
        }
        i = end.max(i + 1);
    }
    s
}

/// The preview of an incomplete formula: its open parts completed with empty slots; None when even that is not a
/// formula the engine draws (buildFormulaDraftPreview).
pub fn preview(latex: &str) -> Option<String> {
    let mut s = complete_array(latex);
    s = complete_groups(&s);
    s = complete_arguments_preview(&s);
    if let Some(at) = trailing_script(&s) {
        s.insert_str(at + 1, "{\\placeholder{}}");
    }
    // \left or \right at the very end takes a null delimiter; open \left get their \right.
    let t = trim_latex_end(&s);
    if t.ends_with("\\left") || t.ends_with("\\right") {
        s.push('.');
    }
    let open = {
        let mut depth = 0usize;
        for (i, _) in s.match_indices('\\') {
            if escaped(&s, i) {
                continue;
            }
            match &s[i + 1..command_end(&s, i)] {
                "left" => depth += 1,
                "right" => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        depth
    };
    s.push_str(&"\\right.".repeat(open));
    if let Some(open) = open_environments(&s).filter(|o| !o.is_empty()) {
        let closing: String = open.iter().rev().map(|n| format!("\\end{{{n}}}")).collect();
        s = format!("{s}\\placeholder{{}}{closing}");
    }
    validate(&s).is_none().then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_formulas_pass_and_incomplete_ones_say_why() {
        assert_eq!(validate("\\frac{a}{b}"), None);
        assert_eq!(validate("\\frac{a"), Some("unbalanced-group"));
        assert_eq!(validate("\\begin{matrix}a"), Some("incomplete-environment"));
        assert_eq!(validate("\\left( x"), Some("incomplete-delimiter"));
        assert_eq!(validate("x^"), Some("incomplete-script"));
        assert_eq!(validate("\\frac{a}"), Some("incomplete-command-arguments"));
        assert_eq!(validate("\\foo x"), Some("unknown-command"));
        assert_eq!(validate("a\\"), Some("incomplete-environment-command"));
        assert_eq!(validate("\\begin"), Some("incomplete-environment-command"));
    }

    #[test]
    fn an_incomplete_formula_previews_with_empty_slots() {
        assert_eq!(
            preview("\\frac{a").as_deref(),
            Some("\\frac{a}{\\placeholder{}}")
        );
        assert_eq!(preview("x^").as_deref(), Some("x^{\\placeholder{}}"));
        assert_eq!(preview("\\left( x").as_deref(), Some("\\left( x\\right."));
        assert_eq!(
            preview("\\begin{matrix}a").as_deref(),
            Some("\\begin{matrix}a\\placeholder{}\\end{matrix}")
        );
    }
}
