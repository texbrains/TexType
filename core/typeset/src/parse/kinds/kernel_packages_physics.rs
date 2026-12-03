//! The readings of the physics.sty, braket.sty and bbm.sty commands (crate::commands::Reading) for the package
//! scanner (kernel_packages.rs): each reads its arguments at the cursor and gives its expansion, or None when the
//! input is not its form.
//! Ported from ui/kernel/src/kernel/latex-commands/kernel-packages.ts.

use std::sync::OnceLock;

use regex::{Captures, Regex};

use super::kernel_xparse::{Cursor, XArgs, JS_SPACE};
use crate::commands::kinds::{Bars, Reading};

const BIG: [&str; 4] = ["\\big", "\\Big", "\\bigg", "\\Bigg"];

/// physics `l` before \braces: `*` (no resize) or a manual size.
fn size_argument(c: &mut Cursor, a: &mut XArgs) -> &'static str {
    if a.s(c) {
        return "*";
    }
    BIG.into_iter().find(|size| a.t(c, size)).unwrap_or("")
}

/// physics \braces: `{\left<open>{#}\right<close>}`. The braces (physics `{\ifnum\z@=`}\fi ... \ifnum\z@=`{\fi}`)
/// make it an ordinary atom.
fn braces(size: &str, open: &str, close: &str, body: &str, phantom: &str) -> String {
    match size {
        "*" => format!("{{\\left{open}\\smash{{{body}}}\\right{close}\\vphantom{{{phantom}}}}}"),
        "" => format!("{{\\left{open}{{{body}}}\\right{close}}}"),
        _ => format!("{{{size}l{open}{{{body}}}{size}r{close}}}"),
    }
}

/// physics \fbraces: the function's argument after it, \argopen = \mathopen{}\mathclose\bgroup\left,
/// \argclose = \aftergroup\egroup\right.
fn fbraces(size: &str, open: &str, close: &str, f: &str, body: &str, phantom: &str) -> String {
    match size {
        "*" => format!(
            "{f}\\mathopen{{}}\\mathclose{{\\left{open}\\smash{{{body}}}\\right{close}}}\\vphantom{{{phantom}}}"
        ),
        "" => format!("{f}\\mathopen{{}}\\mathclose{{\\left{open}{{{body}}}\\right{close}}}"),
        _ => format!("{f}\\mathopen{{}}\\mathclose{{{size}l{open}{{{body}}}}}{size}r{close}"),
    }
}

/// `\argopen(#\argclose)`
fn arg_parens(body: &str) -> String {
    format!("\\mathopen{{}}\\mathclose{{\\left({body}\\right)}}")
}

/// physics `l m`: \absolutevalue, \norm, \pqty...
fn braces_command(c: &mut Cursor, a: &mut XArgs, open: &str, close: &str) -> String {
    let size = size_argument(c, a);
    let n = a.m(c);
    let body = a.slot(n);
    braces(size, open, close, &body, &a.copy(n))
}

/// physics `l m m`: \commutator, \anticommutator, \poissonbracket.
fn bracket_command(c: &mut Cursor, a: &mut XArgs, open: &str, close: &str) -> String {
    let size = size_argument(c, a);
    let x = a.m(c);
    let y = a.m(c);
    let body = format!("{},{}", a.slot(x), a.slot(y));
    let phantom = format!("{},{}", a.copy(x), a.copy(y));
    braces(size, open, close, &body, &phantom)
}

/// The optional arguments physics prints as written after the used one (`\qty{a}[b]`).
fn trailing(a: &mut XArgs, parts: &[(Option<usize>, &str, &str)]) -> String {
    let mut out = String::new();
    for &(n, open, close) in parts {
        if let Some(n) = n {
            out += &format!("{open}{}{close}", a.slot(n));
        }
    }
    out
}

/// physics \quantity: `t\big t\Big t\bigg t\Bigg g o d() d||`, in a group.
///   {\ltag\lbrace#5\rtag\rbrace}, \ltag[#6\rtag], \ltag(#7\rtag), \ltag\lvert{#8}\rtag\rvert, else ()
pub fn quantity(c: &mut Cursor, a: &mut XArgs) -> String {
    let mut size = "";
    for big in BIG {
        if size.is_empty() && a.t(c, big) {
            size = big;
        }
    }
    let (l, r) = if size.is_empty() {
        ("\\left".to_string(), "\\right".to_string())
    } else {
        (format!("{size}l"), format!("{size}r"))
    };
    let brace = a.g(c);
    let bracket = a.o(c);
    let paren = a.d(c, "(", ")");
    let bar = a.d(c, "|", "|");
    let body = if let Some(n) = brace {
        let s = a.slot(n);
        format!("{l}\\lbrace {s}{r}\\rbrace ")
            + &trailing(
                a,
                &[(bracket, "[", "]"), (paren, "(", ")"), (bar, "|", "|")],
            )
    } else if let Some(n) = bracket {
        let s = a.slot(n);
        format!("{l}[{s}{r}] ") + &trailing(a, &[(paren, "(", ")"), (bar, "|", "|")])
    } else if let Some(n) = paren {
        let s = a.slot(n);
        format!("{l}({s}{r}) ") + &trailing(a, &[(bar, "|", "|")])
    } else if let Some(n) = bar {
        let s = a.slot(n);
        format!("{l}\\lvert{{{s}}}{r}\\rvert ")
    } else {
        "()".to_string()
    };
    format!("{{{body}}}")
}

// matrices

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

/// A matrix environment whose content is the argument's slot.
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

/// A small matrix in delimiters.
fn small_in(a: &mut XArgs, open: &str, close: &str, n: usize) -> String {
    let m = matrix_slot(a, n, "smallmatrix");
    format!("{{\\left{open}{{{m}}}\\right{close}}}")
}

/// physics \matrixquantity / \smallmatrixquantity: `s g o d() d||`, an ord: {matrix}, \bmqty, \pmqty (\Pmqty
/// starred), \vmqty, else ().
fn matrix_quantity(c: &mut Cursor, a: &mut XArgs, small: bool) -> String {
    let star = a.s(c);
    let brace = a.g(c);
    let bracket = a.o(c);
    let paren = a.d(c, "(", ")");
    let bar = a.d(c, "|", "|");
    let env = if small { "smallmatrix" } else { "matrix" };
    let body = if let Some(n) = brace {
        matrix_slot(a, n, env)
            + &trailing(
                a,
                &[(bracket, "[", "]"), (paren, "(", ")"), (bar, "|", "|")],
            )
    } else if let Some(n) = bracket {
        let m = if small {
            small_in(a, "[", "]", n)
        } else {
            matrix_slot(a, n, "bmatrix")
        };
        m + &trailing(a, &[(paren, "(", ")"), (bar, "|", "|")])
    } else if let Some(n) = paren {
        let m = if star {
            format!("\\left\\lgroup {}\\right\\rgroup ", matrix_slot(a, n, env))
        } else if small {
            small_in(a, "(", ")", n)
        } else {
            matrix_slot(a, n, "pmatrix")
        };
        m + &trailing(a, &[(bar, "|", "|")])
    } else if let Some(n) = bar {
        if small {
            small_in(a, "\\lvert", "\\rvert", n)
        } else {
            matrix_slot(a, n, "vmatrix")
        }
    } else {
        "()".to_string()
    };
    format!("\\mathord{{{body}}}")
}

/// physics' matrices with their brackets fixed (\pmqty, \bmqty, \vmqty, \Pmqty, \mdet and the small ones): `m`,
/// the matrix environment the argument's slot (so each cell can be reached). As physics.sty: the matrix's own
/// \left...\right (an inner atom), or in `braces` (\spmqty is \pqty{...}) a group.
fn bracket_matrix(
    c: &mut Cursor,
    a: &mut XArgs,
    environment: &str,
    (open, close): (&str, &str),
    braces: bool,
) -> String {
    let x = a.m(c);
    let matrix = matrix_slot(a, x, environment);
    match (open.is_empty(), braces) {
        (true, _) => matrix,
        (false, false) => format!("\\left{open}{{{matrix}}}\\right{close}"),
        (false, true) => format!("{{\\left{open}{{{matrix}}}\\right{close}}}"),
    }
}

/// physics \qq (\qqtext): `m`, a text between quads; the slot holds the \text group (so the argument can be
/// reached).
fn quad_text(c: &mut Cursor, a: &mut XArgs) -> String {
    let x = a.m(c);
    a.kinds[x - 1] = "text".into();
    let display = format!("\\text{{{}}}", a.source(x));
    format!("\\quad{}\\quad ", a.slot_as(x, &display))
}

// derivatives

/// physics' \fractype: \frac, or \flatfrac (`\left.#1\middle\slash#2\right.`) when starred.
fn fraction(flat: bool, num: &str, den: &str) -> String {
    if flat {
        format!("\\left.{num}\\middle/{den}\\right.")
    } else {
        format!("\\frac{{{num}}}{{{den}}}")
    }
}

fn power(a: &mut XArgs, n: Option<usize>) -> String {
    match n {
        None => String::new(),
        Some(n) => format!("^{{{}}}", a.slot(n)),
    }
}

/// physics \derivative / \functionalderivative: `s o m g d()`.
///   no f: \fractype{\diffd^{n}}{\diffd #3^{n}} [\argopen(#5\argclose)]
///   f:    \fractype{\diffd^{n} #3}{\diffd #4^{n}}
fn derivative(c: &mut Cursor, a: &mut XArgs, d: &str) -> String {
    let flat = a.s(c);
    let n = a.o(c);
    let x = a.m(c);
    let f = a.g(c);
    let paren = if f.is_none() { a.d(c, "(", ")") } else { None };
    let pow = power(a, n);
    if let Some(f) = f {
        let num = format!("{d}{pow} {}", a.slot(x));
        let den = format!("{d}{}{pow}", a.slot(f));
        return fraction(flat, &num, &den);
    }
    let den = format!("{d}{}{pow}", a.slot(x));
    let op = fraction(flat, &format!("{d}{pow}"), &den);
    match paren {
        None => op,
        Some(p) => op + &arg_parens(&a.slot(p)),
    }
}

/// physics \partialderivative: `s o m g g d()`; with two variables the mixed
/// \fractype{\partial^2 #3}{\partial #4 \partial #5}.
fn partial_derivative(c: &mut Cursor, a: &mut XArgs) -> String {
    let flat = a.s(c);
    let n = a.o(c);
    let x = a.m(c);
    let f = a.g(c);
    let y = if f.is_some() { a.g(c) } else { None };
    let paren = if f.is_none() { a.d(c, "(", ")") } else { None };
    let pow = power(a, n);
    if let (Some(f), Some(y)) = (f, y) {
        let num = format!("\\partial^2 {}", a.slot(x));
        let den = format!("\\partial {} \\partial {}", a.slot(f), a.slot(y));
        return fraction(flat, &num, &den);
    }
    if let Some(f) = f {
        let num = format!("\\partial{pow} {}", a.slot(x));
        let den = format!("\\partial {}{pow}", a.slot(f));
        return fraction(flat, &num, &den);
    }
    let den = format!("\\partial {}{pow}", a.slot(x));
    let op = fraction(flat, &format!("\\partial{pow}"), &den);
    match paren {
        None => op,
        Some(p) => op + &arg_parens(&a.slot(p)),
    }
}

/// physics \differential / \variation: `o g d()`.
///   \diffd^{n};  \mathinner{\diffd^{n}\argopen(#3\argclose)};  \mathinner{\diffd^{n}#2} (#3)
fn differential(c: &mut Cursor, a: &mut XArgs, d: &str) -> String {
    let n = a.o(c);
    let x = a.g(c);
    let paren = a.d(c, "(", ")");
    let pow = power(a, n);
    if let Some(x) = x {
        let s = a.slot(x);
        return format!("\\mathinner{{{d}{pow}{s}}}") + &trailing(a, &[(paren, "(", ")")]);
    }
    if let Some(p) = paren {
        let s = a.slot(p);
        return format!("\\mathinner{{{d}{pow}{}}}", arg_parens(&s));
    }
    format!("{d}{pow}")
}

// vector calculus

/// physics \gradient, \curl, \laplacian: `g o d()`.
///   \grad: \vnabla #1 | \fbraces{[}{]}{\vnabla}{#2} | \fbraces{(}{)}{\vnabla}{#3} | \vnabla
///   \curl: \vnabla\cross #1 | \vnabla\cross\quantity[#2] | \vnabla\cross\quantity(#3) | \vnabla\cross
fn vector_operator(c: &mut Cursor, a: &mut XArgs, op: &str, fbraced: bool) -> String {
    let x = a.g(c);
    let bracket = a.o(c);
    let paren = a.d(c, "(", ")");
    if let Some(x) = x {
        let s = a.slot(x);
        return format!("{op} {s}") + &trailing(a, &[(bracket, "[", "]"), (paren, "(", ")")]);
    }
    if let Some(b) = bracket {
        let s = a.slot(b);
        let body = if fbraced {
            fbraces("", "[", "]", op, &s, "")
        } else {
            format!("{op}{{\\left[{s}\\right]}}")
        };
        return body + &trailing(a, &[(paren, "(", ")")]);
    }
    if let Some(p) = paren {
        let s = a.slot(p);
        return if fbraced {
            fbraces("", "(", ")", op, &s, "")
        } else {
            format!("{op}{{\\left({s}\\right)}}")
        };
    }
    op.to_string()
}

/// physics \opbraces (\tr, \Tr, \Res with the trig option): `g o d()`, \fbraces{\lbrace}{\rbrace}, [ ], ( )
/// after the operator.
fn op_braces(c: &mut Cursor, a: &mut XArgs, op: &str) -> String {
    let brace = a.g(c);
    let bracket = a.o(c);
    let paren = a.d(c, "(", ")");
    if let Some(b) = brace {
        let s = a.slot(b);
        return fbraces("", "\\lbrace", "\\rbrace", op, &s, "")
            + &trailing(a, &[(bracket, "[", "]"), (paren, "(", ")")]);
    }
    if let Some(b) = bracket {
        let s = a.slot(b);
        return fbraces("", "[", "]", op, &s, "") + &trailing(a, &[(paren, "(", ")")]);
    }
    if let Some(p) = paren {
        let s = a.slot(p);
        return fbraces("", "(", ")", op, &s, "");
    }
    op.to_string()
}

/// physics \trigbraces: `o d()`: #1^{#2}\argopen(#3\argclose), else #1[#2]. For a function plain LaTeX defines
/// (\sin, \log, ...) only the physics form with a power, `\cos[2](x)`, is read here: \sin(x) keeps its LaTeX
/// meaning.
fn trig_braces(c: &mut Cursor, a: &mut XArgs, op: &str, latex_defines: bool) -> Option<String> {
    if latex_defines {
        // [power] followed by (argument)
        let mut probe = *c;
        if probe.scan_delimited("[", "]").is_none() || probe.peek_token() != Some("(") {
            return None;
        }
    }
    let n = a.o(c);
    let paren = a.d(c, "(", ")");
    let Some(p) = paren else {
        return Some(match n {
            None => op.to_string(),
            Some(n) => format!("{op}[{}]", a.slot(n)),
        });
    };
    let pow = power(a, n);
    Some(format!("{op}{pow}{}", arg_parens(&a.slot(p))))
}

// Dirac

/// physics \innerproduct (\braket, \ip): `s m g`.
///   \left\langle{#2}\middle\vert{#3}\right\rangle (#3 = #2 when absent);
///   starred, no resize: \vphantom{#2#3}\left\langle\smash{#2}\middle\vert\smash{#3}\right\rangle
fn inner_product(a: &mut XArgs, star: bool, x: usize, y: Option<usize>) -> String {
    let ket = y.unwrap_or(x);
    if star {
        let phantom = format!("{}{}", a.copy(x), a.copy(ket));
        let (sx, sk) = (a.slot(x), a.slot(ket));
        return format!(
            "\\vphantom{{{phantom}}}\\left\\langle\\smash{{{sx}}}\\middle\\vert\\smash{{{sk}}}\\right\\rangle "
        );
    }
    let (sx, sk) = (a.slot(x), a.slot(ket));
    format!("\\left\\langle{{{sx}}}\\middle\\vert{{{sk}}}\\right\\rangle ")
}

/// Whether braket.sty's argument has a | of its own (not inside braces).
fn has_top_level_bar(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut depth = 0;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '{' => depth += 1,
            '}' => depth -= 1,
            '|' if depth == 0 => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

/// braket.sty's \braket{\phi|\psi}: one argument with a | of its own, \mathinner{\langle{#1}\rangle}; another
/// input (a star, a second group, no bar) is not this form (physics' \innerproduct is the next).
fn braket_bar(c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    if a.s(c) {
        return None;
    }
    let x = a.m(c);
    if a.g(c).is_some() || !has_top_level_bar(&a.source(x)) {
        return None;
    }
    Some(format!("\\mathinner{{\\langle{{{}}}\\rangle}}", a.slot(x)))
}

/// physics \bra: `s m t\ket s g`; followed by \ket it is their contraction, \braket{#2}{#5} (\braket* if either
/// is starred).
fn bra(c: &mut Cursor, a: &mut XArgs) -> String {
    let star = a.s(c);
    let x = a.m(c);
    // \ket, \ket* (the tokenizer joins a command's stars to its name)
    let next = c.peek_token().map(str::to_string);
    if let Some(next) = next.filter(|t| {
        t.strip_prefix("\\ket")
            .is_some_and(|rest| rest.chars().all(|ch| ch == '*'))
    }) {
        c.scan_token(&next);
        a.literal(&next);
        let ket_star = next.ends_with('*');
        let y = match a.g(c) {
            Some(y) => y,
            None => a.add("", "", "", ""),
        };
        return inner_product(a, star || ket_star, x, Some(y));
    }
    if star {
        let phantom = a.copy(x);
        return format!(
            "\\vphantom{{{phantom}}}\\left\\langle\\smash{{{}}}\\right\\rvert ",
            a.slot(x)
        );
    }
    format!("\\left\\langle{{{}}}\\right\\rvert ", a.slot(x))
}

/// physics \ket: `s m`.
fn ket(c: &mut Cursor, a: &mut XArgs) -> String {
    let star = a.s(c);
    let x = a.m(c);
    if star {
        let phantom = a.copy(x);
        return format!(
            "\\vphantom{{{phantom}}}\\left\\lvert\\smash{{{}}}\\right\\rangle ",
            a.slot(x)
        );
    }
    format!("\\left\\lvert{{{}}}\\right\\rangle ", a.slot(x))
}

/// physics \outerproduct (\dyad, \ketbra, \op): `s m g`.
fn outer_product(c: &mut Cursor, a: &mut XArgs) -> String {
    let star = a.s(c);
    let x = a.m(c);
    let y = a.g(c).unwrap_or(x);
    if star {
        let phantom = format!("{}{}", a.copy(x), a.copy(y));
        let (sx, sy) = (a.slot(x), a.slot(y));
        return format!("\\vphantom{{{phantom}}}\\left\\lvert\\smash{{{sx}}}\\middle\\rangle\\!\\middle\\langle\\smash{{{sy}}}\\right\\rvert ");
    }
    let (sx, sy) = (a.slot(x), a.slot(y));
    format!("\\left\\lvert{{{sx}}}\\middle\\rangle\\!\\middle\\langle{{{sy}}}\\right\\rvert ")
}

/// physics \expectationvalue (\expval, \ev): `s s m g`.
///   <#3>;  with a state: \vphantom{#3}\left\langle{#4}\middle\vert\smash{#3}\middle\vert{#4}\right\rangle
///   (* : nothing resizes, ** : everything does)
fn expectation_value(c: &mut Cursor, a: &mut XArgs) -> String {
    let star = a.s(c);
    let double = star && a.s(c);
    let op = a.m(c);
    let Some(state) = a.g(c) else {
        if star {
            let phantom = a.copy(op);
            return format!(
                "\\vphantom{{{phantom}}}\\left\\langle\\smash{{{}}}\\right\\rangle ",
                a.slot(op)
            );
        }
        return format!("\\left\\langle{{{}}}\\right\\rangle ", a.slot(op));
    };
    if double {
        let (s1, so, s2) = (a.slot(state), a.slot(op), a.slot(state));
        return format!(
            "\\left\\langle{{{s1}}}\\middle\\vert{{{so}}}\\middle\\vert{{{s2}}}\\right\\rangle "
        );
    }
    if star {
        let phantom = format!("{}{}", a.copy(op), a.copy(state));
        let (s1, so, s2) = (a.slot(state), a.slot(op), a.slot(state));
        return format!("\\vphantom{{{phantom}}}\\left\\langle\\smash{{{s1}}}\\middle\\vert\\smash{{{so}}}\\middle\\vert\\smash{{{s2}}}\\right\\rangle ");
    }
    let phantom = a.copy(op);
    let (s1, so, s2) = (a.slot(state), a.slot(op), a.slot(state));
    format!("\\vphantom{{{phantom}}}\\left\\langle{{{s1}}}\\middle\\vert\\smash{{{so}}}\\middle\\vert{{{s2}}}\\right\\rangle ")
}

/// physics \matrixelement (\mel, \matrixel): `s s m m m`.
fn matrix_element(c: &mut Cursor, a: &mut XArgs) -> String {
    let star = a.s(c);
    let double = star && a.s(c);
    let x = a.m(c);
    let op = a.m(c);
    let y = a.m(c);
    if double {
        let (sx, so, sy) = (a.slot(x), a.slot(op), a.slot(y));
        return format!(
            "\\left\\langle{{{sx}}}\\middle\\vert{{{so}}}\\middle\\vert{{{sy}}}\\right\\rangle "
        );
    }
    if star {
        let phantom = format!("{}{}{}", a.copy(x), a.copy(op), a.copy(y));
        let (sx, so, sy) = (a.slot(x), a.slot(op), a.slot(y));
        return format!("\\vphantom{{{phantom}}}\\left\\langle\\smash{{{sx}}}\\middle\\vert\\smash{{{so}}}\\middle\\vert\\smash{{{sy}}}\\right\\rangle ");
    }
    let phantom = a.copy(op);
    let (sx, so, sy) = (a.slot(x), a.slot(op), a.slot(y));
    format!("\\vphantom{{{phantom}}}\\left\\langle{{{sx}}}\\middle\\vert\\smash{{{so}}}\\middle\\vert{{{sy}}}\\right\\rangle ")
}

/// physics \vev: \expectationvalue{#1}{0}.
fn vacuum_expectation_value(c: &mut Cursor, a: &mut XArgs) -> String {
    let op = a.m(c);
    let phantom = a.copy(op);
    format!(
        "\\vphantom{{{phantom}}}\\left\\langle{{0}}\\middle\\vert\\smash{{{}}}\\middle\\vert{{0}}\\right\\rangle ",
        a.slot(op)
    )
}

/// physics \evaluated (\eval): `s g d[| d(|`, the bar as tall as a \int at least: \left.#2\vphantom{\int}\right\rvert
/// (\left[ or \left( with d[| d(|)
fn evaluated(c: &mut Cursor, a: &mut XArgs) -> String {
    let star = a.s(c);
    let x = a.g(c);
    let bracket = if x.is_none() { a.d(c, "[", "|") } else { None };
    let paren = if x.is_none() && bracket.is_none() {
        a.d(c, "(", "|")
    } else {
        None
    };
    let (open, n) = match (x, bracket, paren) {
        (Some(n), _, _) => (".", n),
        (None, Some(n), _) => ("[", n),
        (None, None, Some(n)) => ("(", n),
        _ => return "\\mathopen{}\\mathclose{\\left.\\vphantom{\\int}\\right\\rvert}".into(),
    };
    if star {
        let phantom = a.copy(n);
        return format!(
            "\\vphantom{{{phantom}}}\\left{open}\\smash{{{}}}\\vphantom{{\\int}}\\right\\rvert ",
            a.slot(n)
        );
    }
    format!(
        "\\left{open}{}\\vphantom{{\\int}}\\right\\rvert ",
        a.slot(n)
    )
}

// braket.sty

/// braket.sty's argument split at its own | (|| is one double bar), as slots.
fn bar_parts(c: &mut Cursor, a: &mut XArgs) -> Option<(Vec<usize>, Vec<String>)> {
    let text = c.scan_group()?;
    a.literal("{");
    let mut slots = Vec::new();
    let mut bars = Vec::new();
    for (i, part) in tokenize_bars(&text).into_iter().enumerate() {
        if i % 2 == 1 {
            a.literal(&part);
            bars.push(part);
        } else {
            slots.push(a.add("", crate::parse::js::trim(&part), "", ""));
        }
    }
    a.literal("}");
    Some((slots, bars))
}

/// Split at the | not inside braces: [part, bar, part, bar, part...]; || and \| are double bars.
fn tokenize_bars(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let slice = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    let mut out = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                if chars.get(i + 1) == Some(&'|') && depth == 0 {
                    out.push(slice(start, i));
                    out.push("\\|".into());
                    start = i + 2;
                }
                i += 1;
            }
            '{' => depth += 1,
            '}' => depth -= 1,
            '|' if depth == 0 => {
                let double = chars.get(i + 1) == Some(&'|');
                out.push(slice(start, i));
                out.push(if double { "||" } else { "|" }.into());
                if double {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(slice(start.min(chars.len()), chars.len()));
    out
}

fn middle(bar: &str) -> &'static str {
    if bar == "|" {
        "\\middle|"
    } else {
        "\\middle\\|"
    }
}

/// braket.sty \Braket: \left\langle{#1}\right\rangle, each | of #1 is `}\,\middle|\,{` (\BraVert), || and \|
/// `}\,\middle\|\,{` (\BraDoubleVert).
fn big_braket(c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    let (slots, bars) = bar_parts(c, a)?;
    let mut out = format!("\\left\\langle{{{}}}", a.slot(slots[0]));
    for (i, bar) in bars.iter().enumerate() {
        out += &format!("\\,{}\\,{{{}}}", middle(bar), a.slot(slots[i + 1]));
    }
    Some(out + "\\right\\rangle ")
}

/// braket.sty \Set: \left\{\:{#1}\:\right\}, each | `}\;\middle|\;{` (\SetVert).
fn big_set(c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    let (slots, bars) = bar_parts(c, a)?;
    let mut out = format!("\\left\\{{\\:{{{}}}", a.slot(slots[0]));
    for (i, bar) in bars.iter().enumerate() {
        out += &format!("\\;{}\\;{{{}}}", middle(bar), a.slot(slots[i + 1]));
    }
    Some(out + "\\:\\right\\} ")
}

/// braket.sty \set: \mathinner{\lbrace\,{#1}\,\rbrace}, each | `}\mid{` (\midvert).
fn small_set(c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    let (slots, bars) = bar_parts(c, a)?;
    let mut out = format!("\\mathinner{{\\lbrace\\,{{{}}}", a.slot(slots[0]));
    for (i, bar) in bars.iter().enumerate() {
        let sep = if bar == "|" { "\\mid" } else { "\\|" };
        out += &format!("{sep}{{{}}}", a.slot(slots[i + 1]));
    }
    Some(out + "\\,\\rbrace}")
}

/// \vectorbold and the like: the argument in one style, starred in another.
fn vector_style(c: &mut Cursor, a: &mut XArgs, plain: &str, starred: &str) -> String {
    let star = a.s(c);
    let n = a.m(c);
    let x = a.slot(n);
    (if star { starred } else { plain }).replace("#", &x)
}

/// \principalvalue and \PV: the sign, with the argument as an ord.
fn principal_value(c: &mut Cursor, a: &mut XArgs, sign: &str) -> String {
    match a.g(c) {
        None => sign.to_string(),
        Some(x) => format!("{sign}\\mathord{{{}}}", a.slot(x)),
    }
}

/// A physics, braket.sty or bbm.sty reading at the cursor: its expansion, or None when the input is not its form
/// (or the reading is not one of these packages').
pub fn read(reading: &Reading, c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    use Reading as R;
    Some(match *reading {
        R::Quantity => quantity(c, a),
        R::Braces {
            open,
            close,
            function: None,
        } => braces_command(c, a, open, close),
        R::Braces {
            open,
            close,
            function: Some(f),
        } => {
            let size = size_argument(c, a);
            let n = a.m(c);
            let body = a.slot(n);
            fbraces(size, open, close, f, &body, &a.copy(n))
        }
        R::Evaluated => evaluated(c, a),
        R::Bracket { open, close } => bracket_command(c, a, open, close),
        R::MatrixQuantity { small } => matrix_quantity(c, a, small),
        R::Matrix {
            environment,
            open,
            close,
            braces,
        } => bracket_matrix(c, a, environment, (open, close), braces),
        R::QuadText => quad_text(c, a),
        R::Style {
            plain,
            starred: Some(starred),
            ..
        } => vector_style(c, a, plain, starred),
        // bbm.sty \mathbbm{...}
        R::Style {
            plain,
            starred: None,
            ..
        } => {
            let n = a.m(c);
            plain.replace('#', &a.slot(n))
        }
        R::VectorOperator { op, fbraced } => vector_operator(c, a, op, fbraced),
        R::OpBraces { op } => op_braces(c, a, op),
        R::PrincipalValue { sign } => principal_value(c, a, sign),
        R::Trig { op, latex_defines } => return trig_braces(c, a, op, latex_defines),
        R::Differential { d } => differential(c, a, d),
        R::Derivative { d } => derivative(c, a, d),
        R::PartialDerivative => partial_derivative(c, a),
        R::Bra => bra(c, a),
        R::Ket => ket(c, a),
        R::InnerProduct => {
            let star = a.s(c);
            let x = a.m(c);
            let y = a.g(c);
            inner_product(a, star, x, y)
        }
        R::BraketBar => return braket_bar(c, a),
        R::OuterProduct => outer_product(c, a),
        R::ExpectationValue => expectation_value(c, a),
        R::VacuumExpectationValue => vacuum_expectation_value(c, a),
        R::MatrixElement => matrix_element(c, a),
        R::Bars(Bars::Braket) => return big_braket(c, a),
        R::Bars(Bars::BigSet) => return big_set(c, a),
        R::Bars(Bars::SmallSet) => return small_set(c, a),
        R::Number
        | R::NumberUnit { .. }
        | R::Unit
        | R::Angle
        | R::NumberList
        | R::NumberUnitList
        | R::NumberRange
        | R::NumberUnitRange => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_split_outside_braces() {
        assert_eq!(tokenize_bars("a|b||c"), vec!["a", "|", "b", "||", "c"]);
        assert_eq!(tokenize_bars("{a|b}\\|c"), vec!["{a|b}", "\\|", "c"]);
        assert!(has_top_level_bar("\\phi|\\psi"));
        assert!(!has_top_level_bar("{a|b}"));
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
}
