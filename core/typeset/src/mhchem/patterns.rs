//! The patterns the state machines test the input against, by name. Each gives the matched part (a string, or a
//! list for patterns with several groups) and the rest of the input, or nothing. The original patterns are
//! JavaScript regular expressions; where they need lookaround the test is written out by hand, and `\s` means
//! JavaScript's white space.

use regex::Regex;

use super::Error;

/// What a pattern matched: one string, or the groups of a pattern with several (a group may be missing).
#[derive(Clone, Debug)]
pub(super) enum M {
    S(String),
    A(Vec<Option<String>>),
}

impl M {
    /// The match as a string, as JavaScript makes one (a list joins with commas).
    pub(super) fn js(&self) -> String {
        match self {
            M::S(s) => s.clone(),
            M::A(v) => v
                .iter()
                .map(|x| x.as_deref().unwrap_or(""))
                .collect::<Vec<_>>()
                .join(","),
        }
    }

    /// `m[i]`: a list's group, or a string's character.
    pub(super) fn at(&self, i: usize) -> Option<String> {
        match self {
            M::S(s) => s.chars().nth(i).map(String::from),
            M::A(v) => v.get(i).cloned().flatten(),
        }
    }
}

pub(super) type Hit<'a> = Option<(M, &'a str)>;

const JS_SPACE: &str = r"[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";

/// JavaScript's `\s`.
pub(super) fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\x0B' | '\x0C' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// A pattern source with `\s` turned into JavaScript's white space class.
pub(super) fn js_regex(src: &str) -> String {
    let mut out = String::new();
    let mut chars = src.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push_str(JS_SPACE),
            Some(n) => {
                out.push('\\');
                out.push(n);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn first(s: &str) -> Option<char> {
    s.chars().next()
}

/// The first `n` bytes matched, the match being the whole matched text.
fn lit(input: &str, n: usize) -> Hit<'_> {
    Some((M::S(input[..n].to_string()), &input[n..]))
}

/// A regular expression's match as the generic matcher gives it: groups 1 and 2 if there is a second, else
/// group 1 if it is not empty, else the whole match.
fn generic<'a>(re: &Regex, input: &'a str) -> Hit<'a> {
    let c = re.captures(input)?;
    let whole = c.get(0)?;
    let g1 = c.get(1).map(|m| m.as_str()).filter(|s| !s.is_empty());
    let g2 = c.get(2).map(|m| m.as_str()).filter(|s| !s.is_empty());
    let m = if let Some(g2) = g2 {
        M::A(vec![
            c.get(1).map(|m| m.as_str().to_string()),
            Some(g2.to_string()),
        ])
    } else if let Some(g1) = g1 {
        M::S(g1.to_string())
    } else {
        M::S(whole.as_str().to_string())
    };
    Some((m, &input[whole.end()..]))
}

/// All groups of a regular expression's match, if the match is not empty.
fn groups<'a>(re: &Regex, input: &'a str, count: usize) -> Hit<'a> {
    let c = re.captures(input)?;
    let whole = c.get(0)?;
    if whole.as_str().is_empty() {
        return None;
    }
    let v = (1..=count)
        .map(|i| c.get(i).map(|m| m.as_str().to_string()))
        .collect();
    Some((M::A(v), &input[whole.end()..]))
}

/// The end of the input or one of `\s , ; ) ] }` next.
fn sep_after(s: &str) -> bool {
    first(s).is_none_or(|c| is_space(c) || matches!(c, ',' | ';' | ')' | ']' | '}'))
}

/// No latin letter next.
fn no_letter_after(s: &str) -> bool {
    first(s).is_none_or(|c| !c.is_ascii_alphabetic())
}

const GREEK: [&str; 35] = [
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi",
    "psi", "omega", "Gamma", "Delta", "Theta", "Lambda", "Xi", "Pi", "Sigma", "Upsilon", "Phi",
    "Psi", "Omega",
];

/// `\\(greek)(?:\s+|\{\}|(?![a-zA-Z]))`: the length of a greek letter command (no name is a prefix of another).
fn greek_command(s: &str) -> Option<usize> {
    let rest = s.strip_prefix('\\')?;
    let name = GREEK.iter().find(|n| rest.starts_with(**n))?;
    let after = &rest[name.len()..];
    let tail = if first(after).is_some_and(is_space) {
        after.len() - after.trim_start_matches(is_space).len()
    } else if after.starts_with("{}") {
        2
    } else if no_letter_after(after) {
        0
    } else {
        return None;
    };
    Some(1 + name.len() + tail)
}

fn letters(input: &str) -> Hit<'_> {
    let mut i = 0;
    loop {
        let rest = &input[i..];
        match first(rest) {
            Some(c)
                if c.is_ascii_alphabetic()
                    || ('\u{3B1}'..='\u{3C9}').contains(&c)
                    || ('\u{391}'..='\u{3A9}').contains(&c)
                    || c == '?'
                    || c == '@' =>
            {
                i += c.len_utf8();
            }
            _ => match greek_command(rest) {
                Some(n) => i += n,
                None => break,
            },
        }
    }
    if i == 0 {
        None
    } else {
        lit(input, i)
    }
}

/// A begin or end mark of `observe`: a string, or one of its regular expressions.
#[derive(Clone, Copy)]
enum P {
    S(&'static str),
    /// `^\\[a-zA-Z]+\{`
    CmdBrace,
    /// `^\([a-z]{1,3}(?=[\),])`
    StateParen,
    /// `^(?=\{)`
    BeforeBrace,
}

impl P {
    fn truthy(self) -> bool {
        !matches!(self, P::S(""))
    }

    fn len_at(self, s: &str) -> Option<usize> {
        match self {
            P::S(t) => s.starts_with(t).then_some(t.len()),
            P::CmdBrace => re!(r"^\\[a-zA-Z]+\{").find(s).map(|m| m.end()),
            P::StateParen => {
                let r = s.strip_prefix('(')?;
                let n = r.bytes().take(3).take_while(u8::is_ascii_lowercase).count();
                (n >= 1 && matches!(r.as_bytes().get(n), Some(b')' | b','))).then_some(1 + n)
            }
            P::BeforeBrace => s.starts_with('{').then_some(0),
        }
    }
}

const fn s(t: &'static str) -> P {
    P::S(t)
}

/// Where `end` first matches from `start` on, outside braces.
fn find_end(input: &str, start: usize, end: P) -> Result<Option<(usize, usize)>, Error> {
    let mut braces = 0u32;
    for (i, a) in input[start..].char_indices() {
        let i = i + start;
        if braces == 0 {
            if let Some(n) = end.len_at(&input[i..]) {
                return Ok(Some((i, i + n)));
            }
        }
        if a == '{' {
            braces += 1;
        } else if a == '}' {
            if braces == 0 {
                return Err(Error("ExtraCloseMissingOpen"));
            }
            braces -= 1;
        }
    }
    Ok(None)
}

type Found<'a> = Result<Hit<'a>, Error>;

/// A group between begin and end marks, with balanced braces; `second` reads a second group after it.
fn observe<'a>(input: &'a str, marks: [P; 4], second: Option<[P; 4]>, combine: bool) -> Found<'a> {
    let [beg_excl, beg_incl, end_incl, end_excl] = marks;
    let Some(n) = beg_excl.len_at(input) else {
        return Ok(None);
    };
    let input = &input[n..];
    let Some(n) = beg_incl.len_at(input) else {
        return Ok(None);
    };
    let end = if end_incl.truthy() {
        end_incl
    } else {
        end_excl
    };
    let Some((b, e)) = find_end(input, n, end)? else {
        return Ok(None);
    };
    let first = &input[..if end_incl.truthy() { e } else { b }];
    match second {
        Some(marks2) if marks2[0].truthy() || marks2[1].truthy() => {
            let Some((m2, rest)) = observe(&input[e..], marks2, None, false)? else {
                return Ok(None);
            };
            let m2 = m2.js();
            let m = if combine {
                M::S(format!("{first}{m2}"))
            } else {
                M::A(vec![Some(first.to_string()), Some(m2)])
            };
            Ok(Some((m, rest)))
        }
        _ => Ok(Some((M::S(first.to_string()), &input[e..]))),
    }
}

fn observe1(input: &str, a: P, b: P, c: P, d: P) -> Found<'_> {
    observe(input, [a, b, c, d], None, false)
}

/// `X{...}{...}` with the two groups kept apart.
fn observe2(input: &str, a: P, d: P) -> Found<'_> {
    observe(
        input,
        [a, s(""), s(""), d],
        Some([s("{"), s(""), s(""), s("}")]),
        false,
    )
}

/// `PREFIX\x{...}{...}` as one string.
fn command_two<'a>(input: &'a str, prefix: &'static str) -> Found<'a> {
    observe(
        input,
        [s(prefix), P::CmdBrace, s("}"), s("")],
        Some([s(""), s("{"), s("}"), s("")]),
        true,
    )
}

fn digits_at(s: &str, at: usize) -> usize {
    s.as_bytes()
        .get(at..)
        .map_or(0, |b| b.iter().take_while(|c| c.is_ascii_digit()).count())
}

/// `\s*[A-Z]` next.
fn upper_follows(s: &str) -> bool {
    first(s.trim_start_matches(is_space)).is_some_and(|c| c.is_ascii_uppercase())
}

/// The numeric head of an amount (1/2, $n$/2, 1.5, .5, 2), as its length.
fn amount_head(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let sign = |at: usize| usize::from(matches!(b.get(at), Some(b'+' | b'-')));
    let lower = |at: usize| b.get(at).is_some_and(u8::is_ascii_lowercase);
    if b.first() == Some(&b'(') {
        let i = 1 + sign(1);
        let d = digits_at(s, i);
        if d > 0 && b.get(i + d) == Some(&b'/') {
            let j = i + d + 1;
            let e = digits_at(s, j);
            if e > 0 && b.get(j + e) == Some(&b')') {
                return Some(j + e + 1);
            }
        }
    }
    let i0 = sign(0);
    let d = digits_at(s, i0);
    let num = if d > 0 {
        Some(i0 + d)
    } else if b.get(i0) == Some(&b'$') && lower(i0 + 1) && b.get(i0 + 2) == Some(&b'$') {
        Some(i0 + 3)
    } else if lower(i0) {
        Some(i0 + 1)
    } else {
        None
    };
    if let Some(j) = num {
        let e = digits_at(s, j + 1);
        if b.get(j) == Some(&b'/') && e > 0 {
            return Some(j + 1 + e);
        }
    }
    if d > 0 && matches!(b.get(i0 + d), Some(b'.' | b',')) {
        let e = digits_at(s, i0 + d + 1);
        if e > 0 {
            return Some(i0 + d + 1 + e);
        }
    }
    if b.get(i0) == Some(&b'.') {
        let e = digits_at(s, i0 + 1);
        if e > 0 {
            return Some(i0 + 1 + e);
        }
    }
    (d > 0).then_some(i0 + d)
}

/// The amount pattern's regular expression, as the length it matches.
fn amount_number(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let lower = |at: usize| b.get(at).is_some_and(u8::is_ascii_lowercase);
    if let Some(n) = amount_head(s) {
        return Some(if lower(n) && upper_follows(&s[n + 1..]) {
            n + 1
        } else {
            n
        });
    }
    let i0 = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    if lower(i0) && upper_follows(&s[i0 + 1..]) {
        return Some(i0 + 1);
    }
    if b.first() == Some(&b'+') && !first(&s[1..]).is_some_and(is_space) {
        return Some(1);
    }
    None
}

fn amount(input: &str) -> Found<'_> {
    if let Some(n) = amount_number(input) {
        return Ok(lit(input, n));
    }
    if let Some((m, _)) = observe1(input, s(""), s("$"), s("$"), s(""))? {
        let m = m.js();
        let re = re!(
            r"^\$(?:\(?[+\-]?(?:[0-9]*[a-z]?[+\-])?[0-9]*[a-z](?:[+\-][0-9]*[a-z]?)?\)?|\+|-)\$$"
        );
        if re.is_match(&m) {
            return Ok(lit(input, m.len()));
        }
    }
    Ok(None)
}

fn state_of_aggregation(input: &str) -> Found<'_> {
    if let Some((m, rest)) = observe1(input, s(""), P::StateParen, s(")"), s(""))? {
        if sep_after(rest) {
            return Ok(Some((m, rest)));
        }
    }
    let re = re!(r"^(?:\((?:\\ca\s?)?\$[amothc]\$\))");
    Ok(re.find(input).and_then(|m| lit(input, m.end())))
}

fn orbital(input: &str) -> Hit<'_> {
    let b = input.as_bytes();
    let look = |p: usize| no_letter_after(&input[p..]);
    let d = digits_at(input, 0).min(2);
    for k in (1..=d).rev() {
        if matches!(b.get(k), Some(b's' | b'p' | b'd' | b'f' | b'g' | b'h')) && look(k + 1) {
            return lit(input, k + 1);
        }
    }
    for k in (0..=d).rev() {
        if input[k..].starts_with("sp") && look(k + 2) {
            return lit(input, k + 2);
        }
    }
    None
}

/// `(?=\s|$|-?[0-9])`
fn operator_after(s: &str) -> bool {
    let b = s.as_bytes();
    first(s).is_none_or(is_space)
        || b.first().is_some_and(u8::is_ascii_digit)
        || (b.first() == Some(&b'-') && b.get(1).is_some_and(u8::is_ascii_digit))
}

fn operator(input: &str) -> Hit<'_> {
    if input.starts_with('+') {
        return lit(input, 1);
    }
    let one = match input.as_bytes().first() {
        Some(b'-' | b'=' | b'<' | b'>') => &input[..1],
        _ => "\u{0}",
    };
    for cand in [one, "<<", ">>", "\\approx", "$\\approx$"] {
        if input.starts_with(cand) && operator_after(&input[cand.len()..]) {
            return lit(input, cand.len());
        }
    }
    None
}

/// The first candidate the input starts with and that `after` accepts the rest after.
fn first_of<'a>(input: &'a str, cands: &[&str], after: impl Fn(&str) -> bool) -> Hit<'a> {
    let c = cands
        .iter()
        .find(|c| input.starts_with(**c) && after(&input[c.len()..]))?;
    lit(input, c.len())
}

fn when(ok: bool, input: &str, n: usize) -> Hit<'_> {
    if ok {
        lit(input, n)
    } else {
        None
    }
}

/// Tests the pattern called `name`.
pub(super) fn match_<'a>(name: &str, input: &'a str) -> Found<'a> {
    let c0 = first(input);
    let starts = |t: &str| when(input.starts_with(t), input, t.len());
    let one_if = |ok: bool| when(ok, input, c0.map_or(0, char::len_utf8));
    Ok(match name {
        "empty" => input.is_empty().then(|| (M::S(String::new()), input)),
        "else" | "else2" => {
            one_if(c0.is_some_and(|c| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')))
        }
        "space" => one_if(c0.is_some_and(is_space)),
        "space A" => {
            let mut it = input.chars();
            match (it.next(), it.next()) {
                (Some(a), Some(b))
                    if is_space(a) && (b.is_ascii_uppercase() || b == '\\' || b == '$') =>
                {
                    lit(input, a.len_utf8())
                }
                _ => None,
            }
        }
        "space$" => one_if(c0.is_some_and(is_space) && input.chars().count() == 1),
        "a-z" => one_if(c0.is_some_and(|c| c.is_ascii_lowercase())),
        "x" => starts("x"),
        "x$" => one_if(input == "x"),
        "i$" => one_if(input == "i"),
        "letters" => letters(input),
        "\\greek" => greek_command(input).and_then(|n| lit(input, n)),
        "one lowercase latin letter $" => generic(re!(r"^([a-z])[^a-zA-Z]?$"), input),
        "$one lowercase latin letter$ $" => generic(re!(r"^\$([a-z])[^a-zA-Z]\$$"), input),
        "one lowercase greek letter $" => generic(
            re!(
                r"^(?:\$?[\x{3B1}-\x{3C9}]\$?|\$?\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega)\s*\$?)(?:\s+|\{\}|)$"
            ),
            input,
        ),
        "digits" => generic(re!(r"^[0-9]+"), input),
        "-9.,9" => generic(
            re!(r"^[+\-]?(?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))"),
            input,
        ),
        "-9.,9 no missing 0" => generic(re!(r"^[+\-]?[0-9]+(?:[.,][0-9]+)?"), input),
        "(-)(9.,9)(e)(99)" => groups(
            re!(
                r"^(\+\-|\+/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))?(\((?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))\))?(?:(?:([eE])|\s*(\*|x|\\times|\x{D7})\s*10\^)([+\-]?[0-9]+|\{[+\-]?[0-9]+\}))?"
            ),
            input,
            6,
        ),
        "(-)(9)^(-9)" => groups(
            re!(
                r"^(\+\-|\+/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+)?)\^([+\-]?[0-9]+|\{[+\-]?[0-9]+\})"
            ),
            input,
            3,
        ),
        "state of aggregation $" => return state_of_aggregation(input),
        "_{(state of aggregation)}$" => generic(re!(r"^_\{(\([a-z]{1,3}\))\}"), input),
        "{[(" => generic(re!(r"^(?:\\\{|\[|\()"), input),
        ")]}" => generic(re!(r"^(?:\)|\]|\\\})"), input),
        ", " => generic(re!(r"^[,;]\s*"), input),
        "," => generic(re!(r"^[,;]"), input),
        "." => starts("."),
        ". " => generic(re!(r"^([.\x{22C5}\x{B7}\x{2022}])\s*"), input),
        "..." => when(
            input.starts_with("...") && input.as_bytes().get(3) != Some(&b'.'),
            input,
            3,
        ),
        "* " => generic(re!(r"^([*])\s*"), input),
        "^{(...)}" => return observe1(input, s("^{"), s(""), s(""), s("}")),
        "^($...$)" => return observe1(input, s("^"), s("$"), s("$"), s("")),
        "^a" => generic(re!(r"^\^([0-9]+|[^\\_])"), input),
        "^\\x{}{}" => return command_two(input, "^"),
        "^\\x{}" => return observe1(input, s("^"), P::CmdBrace, s("}"), s("")),
        "^\\x" => generic(re!(r"^\^(\\[a-zA-Z]+)\s*"), input),
        "^(-1)" => generic(re!(r"^\^(-?[0-9]+)"), input),
        "'" => starts("'"),
        "_{(...)}" => return observe1(input, s("_{"), s(""), s(""), s("}")),
        "_($...$)" => return observe1(input, s("_"), s("$"), s("$"), s("")),
        "_9" => generic(re!(r"^_([+\-]?[0-9]+|[^\\])"), input),
        "_\\x{}{}" => return command_two(input, "_"),
        "_\\x{}" => return observe1(input, s("_"), P::CmdBrace, s("}"), s("")),
        "_\\x" => generic(re!(r"^_(\\[a-zA-Z]+)\s*"), input),
        "^_" => {
            let ok =
                input.starts_with("^_") || input.starts_with("_^") || input == "^" || input == "_";
            when(ok, input, 1)
        }
        "{}" => starts("{}"),
        "{...}" => return observe1(input, s(""), s("{"), s("}"), s("")),
        "{(...)}" => return observe1(input, s("{"), s(""), s(""), s("}")),
        "$...$" => return observe1(input, s(""), s("$"), s("$"), s("")),
        "${(...)}$" => return observe1(input, s("${"), s(""), s(""), s("}$")),
        "$(...)$" => return observe1(input, s("$"), s(""), s(""), s("$")),
        "=<>" => one_if(matches!(c0, Some('=' | '<' | '>'))),
        "#" => one_if(matches!(c0, Some('#' | '\u{2261}'))),
        "+" => starts("+"),
        "-$" => {
            let ok = input.strip_prefix('-').is_some_and(|r| {
                first(r)
                    .is_none_or(|c| is_space(c) || matches!(c, '_' | '}' | ',' | ';' | ']' | '/'))
                    || re!(r"^\([a-z]+\)").is_match(r)
            });
            when(ok, input, 1)
        }
        "-9" => one_if(
            input.starts_with('-') && input.as_bytes().get(1).is_some_and(u8::is_ascii_digit),
        ),
        "- orbital overlap" => {
            let ok = input.strip_prefix('-').is_some_and(|r| {
                (matches!(r.as_bytes().first(), Some(b's' | b'p' | b'd')) && sep_after(&r[1..]))
                    || (r.starts_with("sp") && sep_after(&r[2..]))
            });
            when(ok, input, 1)
        }
        "-" => starts("-"),
        "pm-operator" => generic(re!(r"^(?:\\pm|\$\\pm\$|\+-|\+/-)"), input),
        "operator" => operator(input),
        "arrowUpDown" => first_of(input, &["v", "(v)", "^", "(^)"], sep_after),
        "\\bond{(...)}" => return observe1(input, s("\\bond{"), s(""), s(""), s("}")),
        "->" => generic(
            re!(r"^(?:<->|<-->|->|<-|<=>>|<<=>|<=>|[\x{2192}\x{27F6}\x{21CC}])"),
            input,
        ),
        "CMT" => {
            one_if(matches!(c0, Some('C' | 'M' | 'T')) && input.as_bytes().get(1) == Some(&b'['))
        }
        "[(...)]" => return observe1(input, s("["), s(""), s(""), s("]")),
        "1st-level escape" => generic(re!(r"^(&|\\\\|\\hline)\s*"), input),
        "\\," => generic(re!(r"^\\[, ;:]"), input),
        "\\x{}{}" => return command_two(input, ""),
        "\\x{}" => return observe1(input, s(""), P::CmdBrace, s("}"), s("")),
        "\\ca" => match input.strip_prefix("\\ca") {
            Some(r) if first(r).is_some_and(is_space) => {
                lit(input, input.len() - r.trim_start_matches(is_space).len())
            }
            Some(r) if no_letter_after(r) => lit(input, 3),
            _ => None,
        },
        "\\x" => generic(re!(r"^(?:\\[a-zA-Z]+\s*|\\[_&{}%])"), input),
        "orbital" => orbital(input),
        "others" => generic(re!(r"^[/~|]"), input),
        "\\frac{(...)}" => return observe2(input, s("\\frac{"), s("}")),
        "\\overset{(...)}" => return observe2(input, s("\\overset{"), s("}")),
        "\\underset{(...)}" => return observe2(input, s("\\underset{"), s("}")),
        "\\underbrace{(...)}" => return observe2(input, s("\\underbrace{"), s("}_")),
        "\\color{(...)}0" => return observe1(input, s("\\color{"), s(""), s(""), s("}")),
        "\\color{(...)}{(...)}1" => return observe2(input, s("\\color{"), s("}")),
        "\\color(...){(...)}2" => {
            let marks = [s("\\color"), s("\\"), s(""), P::BeforeBrace];
            return observe(input, marks, Some([s("{"), s(""), s(""), s("}")]), false);
        }
        "\\ce{(...)}" => return observe1(input, s("\\ce{"), s(""), s(""), s("}")),
        "oxidation$" => generic(re!(r"^(?:[+-][IVX]+|\\pm\s*0|\$\\pm\$\s*0)$"), input),
        "d-oxidation$" => generic(re!(r"^(?:[+-]?\s?[IVX]+|\\pm\s*0|\$\\pm\$\s*0)$"), input),
        "roman numeral" => generic(re!(r"^[IVX]+"), input),
        "1/2$" => generic(
            re!(r"^[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])/[0-9]+(?:\$[a-z]\$|[a-z])?$"),
            input,
        ),
        "amount" | "amount2" => return amount(input),
        "(KV letters)," => {
            let b = input.as_bytes();
            let n = if b.first().is_some_and(u8::is_ascii_uppercase) {
                1 + b[1..]
                    .iter()
                    .take(2)
                    .take_while(|c| c.is_ascii_lowercase())
                    .count()
            } else {
                usize::from(b.first() == Some(&b'i'))
            };
            when(n > 0 && b.get(n) == Some(&b','), input, n)
        }
        "formula$" => {
            if re!(r"^\([a-z]+\)$").is_match(input) {
                None
            } else {
                let re = re!(
                    r"^(?:[a-z]|(?:[0-9 +\-,.()]+[a-z])+[0-9 +\-,.()]*|(?:[a-z][0-9 +\-,.()]+)+[a-z]?)$"
                );
                re.find(input).and_then(|m| lit(input, m.end()))
            }
        }
        "uprightEntities" => first_of(
            input,
            &["pH", "pOH", "pC", "pK", "iPr", "iBu"],
            no_letter_after,
        ),
        "/" => generic(re!(r"^\s*(/)\s*"), input),
        "//" => generic(re!(r"^\s*(//)\s*"), input),
        "*" => generic(re!(r"^\s*[*.]\s*"), input),
        _ => return Err(Error("MhchemBugP")),
    })
}
