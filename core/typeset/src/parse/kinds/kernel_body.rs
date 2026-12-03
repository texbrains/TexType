//! The package commands defined by a body (crate::commands::Defined with `xparse`: physics.sty, braket.sty,
//! bbm.sty) for the package scanner (kernel_packages.rs): the arguments are read by the entry's signature at the
//! cursor, then the body is expanded with them, each argument the user can edit a slot.

use std::sync::OnceLock;

use regex::{Captures, Regex};

use super::kernel_braket::has_top_level_bar;
use super::kernel_xparse::{Cursor, XArgs, JS_SPACE};
use crate::commands::args::{self, Arg};
use crate::parse::js::trim;

/// An argument as the signature read it.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    /// not given (xparse's -NoValue-)
    Absent,
    /// a star
    True,
    /// the token a `t` found
    Token(String),
    /// an argument with a source: its number among the arguments read (its slot)
    Arg(usize),
}

impl Value {
    fn given(&self) -> bool {
        *self != Value::Absent
    }
}

/// A body read at the cursor by its signature: its expansion, or None when the input is not its form.
pub fn read(signature: &str, body: &str, c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    let values = arguments(signature, c, a)?;
    let mut out = String::new();
    expand(body, &values, a, false, &mut out);
    Some(out)
}

/// The arguments of a signature at the cursor, by their place in it; None when a check of the form fails.
fn arguments(signature: &str, c: &mut Cursor, a: &mut XArgs) -> Option<Vec<Value>> {
    let signature = args::parse(signature).ok()?;
    let mut values: Vec<Value> = Vec::with_capacity(signature.len());
    // the stars written after a `t` command, for the `s` right after it
    let mut token_stars: Option<usize> = None;
    for (i, arg) in signature.iter().enumerate() {
        let stars = token_stars.take();
        let wanted = arg.conditions().all(|(n, given)| {
            n.checked_sub(1)
                .and_then(|n| values.get(n))
                .is_some_and(Value::given)
                == given
        });
        if !wanted {
            values.push(Value::Absent);
            continue;
        }
        if arg.kind == Some("given") && c.peek_token() != Some(opening(arg)) {
            return None;
        }
        let value = match arg.letter.as_bytes()[0] {
            b's' => {
                let star = match stars {
                    Some(n) => n > 0,
                    None => a.s(c),
                };
                if star {
                    Value::True
                } else {
                    Value::Absent
                }
            }
            b't' => {
                let before_s = signature.get(i + 1).is_some_and(|next| next.letter == "s");
                token(c, a, arg, before_s, &mut token_stars)
            }
            b'm' => Value::Arg(a.m(c)),
            b'G' => {
                let default = &arg.letter[2..arg.letter.len() - 1];
                Value::Arg(a.g(c).unwrap_or_else(|| a.add("", default, "", "")))
            }
            _ => {
                let n = match arg.letter {
                    "g" => a.g(c),
                    "o" => a.o(c),
                    d => {
                        let (open, close) = delimiters(d);
                        a.d(c, &open, &close)
                    }
                };
                n.map_or(Value::Absent, Value::Arg)
            }
        };
        match (arg.kind, &value) {
            (Some("none"), v) if v.given() => return None,
            (Some("bar"), Value::Arg(n)) if !has_top_level_bar(&a.source(*n)) => return None,
            _ => {}
        }
        values.push(value);
    }
    Some(values)
}

/// The delimiters of a `d<open><close>`.
fn delimiters(letter: &str) -> (String, String) {
    let mut chars = letter.chars().skip(1);
    let open = chars.next().map(String::from).unwrap_or_default();
    let close = chars.next().map(String::from).unwrap_or_default();
    (open, close)
}

/// The token an argument begins with.
fn opening<'a>(arg: &Arg<'a>) -> &'a str {
    match arg.letter {
        "o" => "[",
        "g" | "m" => "<{>",
        l if l.starts_with('d') => l.get(1..2).unwrap_or(""),
        l => l.get(1..).unwrap_or(""),
    }
}

/// `t`: one of its tokens, if it comes next. Before an `s`, a command with stars written after it (`\ket*`): the
/// stars are that `s`.
fn token(
    c: &mut Cursor,
    a: &mut XArgs,
    arg: &Arg,
    before_s: bool,
    token_stars: &mut Option<usize>,
) -> Value {
    let Some(next) = c.peek_token().map(str::to_string) else {
        return Value::Absent;
    };
    for t in arg.tokens() {
        let stars = if next == t {
            Some(0)
        } else if before_s && t.starts_with('\\') {
            next.strip_prefix(t)
                .filter(|rest| !rest.is_empty() && rest.chars().all(|ch| ch == '*'))
                .map(str::len)
        } else {
            None
        };
        if let Some(n) = stars {
            a.t(c, &next);
            if before_s {
                *token_stars = Some(n);
            }
            return Value::Token(t.to_string());
        }
    }
    Value::Absent
}

/// Argument n (from 1) of the signature.
fn value_of(values: &[Value], n: usize) -> Value {
    n.checked_sub(1)
        .and_then(|i| values.get(i))
        .cloned()
        .unwrap_or(Value::Absent)
}

/// The group at `at` (`{...}`): its content and the index after it.
fn group(body: &str, at: usize) -> Option<(&str, usize)> {
    let b = body.as_bytes();
    if b.get(at) != Some(&b'{') {
        return None;
    }
    let mut depth = 0;
    let mut i = at;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&body[at + 1..i], i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// `#n` at `at`: n and the index after it.
fn parameter(body: &str, at: usize) -> Option<(usize, usize)> {
    let b = body.as_bytes();
    if b.get(at) != Some(&b'#') {
        return None;
    }
    let n = b.get(at + 1).filter(|d| (b'1'..=b'9').contains(d))?;
    Some(((n - b'0') as usize, at + 2))
}

/// The body with the arguments put in; `copy`: inside a phantom (an argument is a copy, never its slot).
fn expand(body: &str, values: &[Value], a: &mut XArgs, copy: bool, out: &mut String) {
    let b = body.as_bytes();
    let value = |n: usize| value_of(values, n);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'#' => {
                // `#+n`: read as `#n`, a slot again
                let again = b.get(i + 1) == Some(&b'+');
                let parsed = match b.get(i + 1 + again as usize) {
                    Some(d @ b'1'..=b'9') => Some(((d - b'0') as usize, i + 2 + again as usize)),
                    _ => None,
                };
                let Some((n, after)) = parsed else {
                    out.push('#');
                    i += 1;
                    continue;
                };
                i = after;
                match value(n) {
                    Value::Arg(k) if copy => out.push_str(&a.copy(k)),
                    Value::Arg(k) if again => out.push_str(&a.slot_again(k)),
                    Value::Arg(k) => out.push_str(&a.slot(k)),
                    Value::Token(t) => out.push_str(&t),
                    Value::True | Value::Absent => {}
                }
            }
            b'\\' => {
                let start = i;
                i += 1;
                while i < b.len() && b[i].is_ascii_alphabetic() {
                    i += 1;
                }
                if i == start + 1 {
                    // a control symbol (`\,`, `\{`)
                    i = (i + 1).min(b.len());
                    while !body.is_char_boundary(i) {
                        i += 1;
                    }
                    out.push_str(&body[start..i]);
                    continue;
                }
                let name = &body[start + 1..i];
                if let Some(after) = conditional(name, body, i, values, a, copy, out) {
                    i = after;
                    continue;
                }
                match name {
                    "vphantom" => {
                        if let Some((inner, after)) = group(body, i) {
                            out.push_str("\\vphantom{");
                            expand(inner, values, a, true, out);
                            out.push('}');
                            i = after;
                            continue;
                        }
                    }
                    "begin" => {
                        if let Some((environment, n, after)) = matrix_of_argument(body, i) {
                            if let Value::Arg(k) = value(n) {
                                out.push_str(&matrix_slot(a, k, environment));
                                i = after;
                                continue;
                            }
                        }
                    }
                    "text" => {
                        let argument = group(body, i).and_then(|(inner, after)| {
                            parameter(inner, 0)
                                .filter(|p| p.1 == inner.len())
                                .map(|p| (p.0, after))
                        });
                        if let Some((n, after)) = argument {
                            if let Value::Arg(k) = value(n) {
                                out.push_str(&text_slot(a, k));
                                i = after;
                                continue;
                            }
                        }
                    }
                    _ => {}
                }
                out.push_str(&body[start..i]);
            }
            _ => {
                let start = i;
                while i < b.len() && b[i] != b'#' && b[i] != b'\\' {
                    i += 1;
                }
                out.push_str(&body[start..i]);
            }
        }
    }
}

/// xparse's `\IfBooleanTF{#n}{..}{..}`, `\IfValueTF`, `\IfNoValueTF` and their `T` and `F` forms at `at` (after
/// the name): the branch taken expanded; the index after it. None if `name` is none of them.
fn conditional(
    name: &str,
    body: &str,
    at: usize,
    values: &[Value],
    a: &mut XArgs,
    copy: bool,
    out: &mut String,
) -> Option<usize> {
    let (test, branches) = ["IfBoolean", "IfValue", "IfNoValue"]
        .into_iter()
        .find_map(|t| name.strip_prefix(t).map(|rest| (t, rest)))?;
    if !matches!(branches, "TF" | "T" | "F") {
        return None;
    }
    let (argument, mut i) = group(body, at)?;
    let (n, _) = parameter(argument, 0)?;
    let given = value_of(values, n).given();
    let truth = if test == "IfNoValue" { !given } else { given };
    let mut taken = None;
    for when in branches.chars().map(|ch| ch == 'T') {
        let (content, after) = group(body, i)?;
        i = after;
        if when == truth {
            taken = Some(content);
        }
    }
    if let Some(content) = taken {
        expand(content, values, a, copy, out);
    }
    Some(i)
}

/// `{<environment>}#n\end{<environment>}` at `at` (after `\begin`): a matrix whose content is argument n.
fn matrix_of_argument(body: &str, at: usize) -> Option<(&str, usize, usize)> {
    let (environment, after) = group(body, at)?;
    let (n, after) = parameter(body, after)?;
    let end = format!("\\end{{{environment}}}");
    body[after..]
        .starts_with(&end)
        .then_some((environment, n, after + end.len()))
}

fn matrix_of(rows: f64, cols: f64, cell: impl Fn(usize, usize) -> String) -> Option<String> {
    if !(rows > 0.0 && cols > 0.0 && rows <= 20.0 && cols <= 20.0) {
        return None;
    }
    let (rows, cols) = (rows as usize, cols as usize);
    Some(
        (0..rows)
            .map(|i| (0..cols).map(|j| cell(i, j)).collect::<Vec<_>>().join("&"))
            .collect::<Vec<_>>()
            .join("\\\\"),
    )
}

/// `+s` of a string of digits.
fn number(s: &str) -> f64 {
    s.parse().unwrap_or(f64::NAN)
}

/// physics' matrix generators inside a matrix's content, written out as TeX expands them (\identitymatrix,
/// \paulimatrix, \xmatrix, \zeromatrix).
fn expand_matrix_generators(content: &str) -> String {
    type Expand = fn(&Captures) -> Option<String>;
    static GENERATORS: OnceLock<Vec<(Regex, Expand)>> = OnceLock::new();
    let generators = GENERATORS.get_or_init(|| {
        let re = |p: &str| Regex::new(&p.replace("{S}", JS_SPACE)).expect("generator pattern");
        vec![
            (
                re(r"\\(?:imat|identitymatrix){S}*\{{S}*([0-9]+){S}*\}"),
                (|m: &Captures| {
                    let n = number(&m[1]);
                    matrix_of(n, n, |i, j| if i == j { "1" } else { "0" }.into())
                }) as Expand,
            ),
            (
                re(r"\\(?:pmat|paulimatrix){S}*\{{S}*([0-3xyz]){S}*\}"),
                |m: &Captures| {
                    Some(
                        match &m[1] {
                            "0" => "1&0\\\\0&1",
                            "1" | "x" => "0&1\\\\1&0",
                            "2" | "y" => "0&-i\\\\i&0",
                            _ => "1&0\\\\0&-1",
                        }
                        .into(),
                    )
                },
            ),
            (
                re(r"\\(?:xmat|xmatrix)(\*?){S}*\{([^{}]*)\}{S}*\{{S}*([0-9]+){S}*\}{S}*\{{S}*([0-9]+){S}*\}"),
                |m: &Captures| {
                    let star = !m[1].is_empty();
                    let x = m[2].to_string();
                    let (r, cols) = (number(&m[3]), number(&m[4]));
                    matrix_of(r, cols, |i, j| {
                        if !star {
                            return x.clone();
                        }
                        let row = if r > 1.0 { (i + 1).to_string() } else { String::new() };
                        let col = if cols > 1.0 { (j + 1).to_string() } else { String::new() };
                        format!("{x}_{{{row}{col}}}")
                    })
                },
            ),
            (
                re(r"\\(?:zmat|zeromatrix){S}*\{{S}*([0-9]+){S}*\}(?:{S}*\{{S}*([0-9]+){S}*\})?"),
                |m: &Captures| {
                    let r = number(&m[1]);
                    let cols = m.get(2).map_or(r, |c| number(c.as_str()));
                    matrix_of(r, cols, |_, _| "0".into())
                },
            ),
        ]
    });
    let mut content = content.to_string();
    for (pattern, expand) in generators {
        content = pattern
            .replace_all(&content, |m: &Captures| {
                expand(m).unwrap_or_else(|| m[0].to_string())
            })
            .into_owned();
    }
    content
}

/// A matrix environment whose content is the argument's slot (so each cell can be reached).
fn matrix_slot(a: &mut XArgs, n: usize, environment: &str) -> String {
    a.kinds[n - 1] = format!("matrix:{environment}");
    let cells = expand_matrix_generators(&a.source(n));
    // amsmath's matrices take no `[...]`: a first `[` is a cell's (`\pmqty[x]{a}` reads `[` as its argument)
    let guard = if cells.trim_start().starts_with('[') {
        "{}"
    } else {
        ""
    };
    let display = format!("\\begin{{{environment}}}{guard}{cells}\\end{{{environment}}}");
    a.slot_as(n, &display)
}

/// A `\text` group whose text is the argument's slot (so the text can be reached).
fn text_slot(a: &mut XArgs, n: usize) -> String {
    a.kinds[n - 1] = "text".into();
    let display = format!("\\text{{{}}}", a.source(n));
    a.slot_as(n, &display)
}

/// An edited matrix slot: the environment's content; anything typed beside the matrix in its slot joins its
/// first or last cell.
pub(super) fn write_matrix(latex: &str, kind: &str) -> String {
    let environment = kind.get("matrix:".len()..).unwrap_or("");
    let begin = format!("\\begin{{{environment}}}");
    let end = format!("\\end{{{environment}}}");
    let (Some(open), Some(close)) = (latex.find(&begin), latex.rfind(&end)) else {
        return latex.to_string();
    };
    if close < open {
        return latex.to_string();
    }
    let inner = latex.get(open + begin.len()..close).unwrap_or("");
    format!(
        "{}{inner}{}",
        trim(&latex[..open]),
        trim(&latex[close + end.len()..])
    )
}

/// An edited text slot: the text of its \text groups (what was typed beside one, at its edge, joins the text).
pub(super) fn write_text(latex: &str, _kind: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(&format!(
            r"\\text{}*\{{((?:[^{{}}]|\{{[^{{}}]*\}})*)\}}",
            super::kernel_xparse::JS_SPACE
        ))
        .expect("text pattern")
    });
    trim(&re.replace_all(latex, "${1}")).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::tokenizer::tokenize;

    fn read_source(signature: &str, body: &str, source: &str) -> Option<(String, Vec<String>)> {
        let tokens = tokenize(source, None);
        let mut c = Cursor {
            tokens: &tokens,
            index: 0,
            stars: 0,
        };
        let mut a = XArgs::default();
        let out = read(signature, body, &mut c, &mut a)?;
        Some((out, a.sources))
    }

    #[test]
    fn bodies_expand_with_slots_copies_and_branches() {
        let slot = super::super::kernel_xparse::slot_command();
        let (out, sources) = read_source(
            "s m g",
            "\\IfValueTF{#3}{<#2|#3>}{\\vphantom{#2}<#2|#2>}",
            "{a}",
        )
        .unwrap();
        assert_eq!(out, format!("\\vphantom{{{{a}}}}<{slot}{{1}}{{a}}|{{a}}>"));
        assert_eq!(sources, vec!["a"]);
        let (out, _) = read_source("o m", "#1^{#1}#2", "[2]{x}").unwrap();
        assert_eq!(out, format!("{slot}{{1}}{{2}}^{{{{2}}}}{slot}{{2}}{{x}}"));
        let (out, _) = read_source("o", "#1#+1", "[2]").unwrap();
        assert_eq!(out, format!("{slot}{{1}}{{2}}{slot}{{1}}{{2}}"));
        let (out, _) = read_source(
            "t\\big\\Big m",
            "\\IfBooleanTF{#1}{#1l}{\\left}(",
            "\\Big{x}",
        )
        .unwrap();
        assert_eq!(out, "\\Bigl(");
        assert!(read_source("o:given d():given", "x", "[2]x").is_none());
        assert!(read_source("s:none m:bar", "x", "{a|b}").is_some());
        assert!(read_source("s:none m:bar", "x", "{a}").is_none());
        let (out, _) = read_source("m", "\\begin{pmatrix}#1\\end{pmatrix}", "{\\imat{2}}").unwrap();
        assert_eq!(
            out,
            format!("{slot}{{1}}{{\\begin{{pmatrix}}1&0\\\\0&1\\end{{pmatrix}}}}")
        );
    }

    #[test]
    fn matrix_generators_expand() {
        assert_eq!(expand_matrix_generators("\\imat{2}"), "1&0\\\\0&1");
        assert_eq!(
            expand_matrix_generators("\\xmat*{a}{2}{1}"),
            "a_{1}\\\\a_{2}"
        );
        assert_eq!(expand_matrix_generators("\\zmat{1}{2}"), "0&0");
        assert_eq!(expand_matrix_generators("\\imat{30}"), "\\imat{30}");
    }

    #[test]
    fn edited_slots_are_written_back() {
        assert_eq!(
            write_matrix("x \\begin{pmatrix}a&b\\end{pmatrix} y", "matrix:pmatrix"),
            "xa&by"
        );
        assert_eq!(write_text(" \\text{if }x", "text"), "if x");
    }
}
