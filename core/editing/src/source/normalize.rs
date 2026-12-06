//! A row's LaTeX as the rows store it (normalizeChineseLatex.ts, mathModeSource.ts), and LaTeX crossing the app's edge
//! in exam-zh's spelling (ui/kernel/src/latex/exam-zh-symbols.ts) or with a mode switch around it (a paste).

use super::scan::escaped;
use regex::{Captures, Regex};
use std::sync::OnceLock;

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("a valid pattern"))
}

/// The upright constants written as standard LaTeX (normalizeCanonicalUprightCommands): `\differentialD` is
/// `\mathrm{d}`, `\mathrm{dx}` is `\mathrm{d}x`.
pub fn canonical_upright(source: &str) -> String {
    const NAMED: &[(&str, &str)] = &[
        ("capitalDifferentialD", "\\mathrm{D}"),
        ("differentialD", "\\mathrm{d}"),
        ("exponentialE", "\\mathrm{e}"),
        ("imaginaryI", "\\mathrm{i}"),
        ("imaginaryJ", "\\mathrm{j}"),
    ];
    static DX: OnceLock<Regex> = OnceLock::new();
    let mut out = String::new();
    let mut i = 0;
    'scan: while i < source.len() {
        if source[i..].starts_with('\\') {
            for (name, standard) in NAMED {
                let end = i + 1 + name.len();
                if source[i + 1..].starts_with(name)
                    && !source[end..].starts_with(|c: char| c.is_ascii_alphabetic())
                {
                    out.push_str(standard);
                    i = end
                        + source[end..]
                            .bytes()
                            .take_while(|&b| b == b' ' || b == b'\t')
                            .count();
                    continue 'scan;
                }
            }
        }
        let c = source[i..].chars().next().expect("a character");
        out.push(c);
        i += c.len_utf8();
    }
    let dx = re(&DX, r"\\(?:mathrm|textrm)\{d([A-Za-z])\}");
    dx.replace_all(&out, "\\mathrm{d}$1").into_owned()
}

/// Whether a character is Chinese text the rows keep in `\text{}`.
fn chinese(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
        || "，。；：！？、（）【】《》“”‘’".contains(c)
}

/// A row's stored LaTeX (normalizeChineseLatex): the canonical upright constants, the input judgment's upright
/// letters, Chinese text in `\text{}`, no math-mode switches.
pub fn stored(source: &str, upright: bool) -> String {
    static ROMAN: OnceLock<Regex> = OnceLock::new();
    static TEXT_GROUP: OnceLock<Regex> = OnceLock::new();
    let canonical = canonical_upright(source);
    let judged = crate::judgment::apply(
        &canonical,
        crate::judgment::Options {
            upright,
            escapes: false,
            typed: false,
            defer_letter_runs: false,
            revert: false,
        },
    );
    let roman = re(
        &ROMAN,
        r"\\(mathrm|textrm)\s*\{([\x{3400}-\x{9fff}\x{f900}-\x{faff}，。；：！？、（）【】《》“”‘’\s]+)\}",
    );
    // spaces inside \mathrm are math mode's (not drawn); inside \textrm they are text
    let text = roman.replace_all(&judged, |c: &Captures| {
        let body = if &c[1] == "mathrm" {
            c[2].split_whitespace().collect::<String>()
        } else {
            c[2].to_string()
        };
        format!("\\text{{{body}}}")
    });
    let text_group = re(
        &TEXT_GROUP,
        r"^\\(?:text|textrm|textnormal|textup|textmd|textbf|textit|textsl|textsf|texttt|mbox|hbox)\s*\{",
    );
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut result = String::new();
    let mut i = 0;
    while i < chars.len() {
        let (at, c) = chars[i];
        // a text group the formula already has stays as it is
        if c == '\\' {
            if let Some(m) = text_group.find(&text[at..]) {
                let open = at + m.end() - 1;
                let end = brace_end(&text, open);
                result.push_str(&text[at..end]);
                while i < chars.len() && chars[i].0 < end {
                    i += 1;
                }
                continue;
            }
        }
        if chinese(c) {
            let mut j = i + 1;
            while j < chars.len()
                && (chinese(chars[j].1)
                    || (chars[j].1 == ' ' && j + 1 < chars.len() && chinese(chars[j + 1].1)))
            {
                j += 1;
            }
            let end = chars.get(j).map_or(text.len(), |&(a, _)| a);
            result.push_str("\\text{");
            result.push_str(&text[at..end]);
            result.push('}');
            i = j;
            continue;
        }
        result.push(c);
        i += 1;
    }
    math_mode_source(&result)
}

/// The end of a brace group opening at `open` (readBracedCommand: no escapes looked at; cut off: the text's end).
fn brace_end(s: &str, open: usize) -> usize {
    let mut depth = 0;
    for (i, b) in s.bytes().enumerate().skip(open) {
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
    }
    s.len()
}

/// A row is in math mode already: comments go, and paired `$`/`$$` switches outside text arguments go too
/// (normalizeMathModeSource; unpaired ones stay, as currency).
pub fn math_mode_source(value: &str) -> String {
    static TEXT: OnceLock<Regex> = OnceLock::new();
    let text = re(
        &TEXT,
        r"^\\(?:text(?:rm|normal|bf|it|sf|tt|up|sl|sc)?|mbox|hbox)\s*\{",
    );
    // comments, to their line's end
    let mut source = String::new();
    let b = value.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && !escaped(value, i) {
            while i < b.len() && b[i] != b'\r' && b[i] != b'\n' {
                i += 1;
            }
            if b.get(i) == Some(&b'\r') && b.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
            i += 1;
            continue;
        }
        let c = value[i..].chars().next().expect("a character");
        source.push(c);
        i += c.len_utf8();
    }
    let b = source.as_bytes();
    let mut switches: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if escaped(&source, i) {
            i += 1;
            continue;
        }
        if b[i] == b'\\' {
            if let Some(m) = text.find(&source[i..]) {
                let mut depth = 1;
                i += m.end();
                while i < b.len() && depth > 0 {
                    if !escaped(&source, i) {
                        if b[i] == b'{' {
                            depth += 1;
                        }
                        if b[i] == b'}' {
                            depth -= 1;
                        }
                    }
                    i += 1;
                }
                continue;
            }
        }
        if b[i] == b'$' {
            let len = if source[i..].starts_with("$$") { 2 } else { 1 };
            switches.push((i, i + len));
            i += len;
            continue;
        }
        i += 1;
    }
    let paired = switches.len() % 2 == 0
        && switches
            .chunks(2)
            .all(|p| p[0].1 - p[0].0 == p[1].1 - p[1].0);
    if !paired {
        return source;
    }
    let mut out = String::new();
    let mut cursor = 0;
    for (start, end) in switches {
        out.push_str(&source[cursor..start]);
        cursor = end;
    }
    out + &source[cursor..]
}

/// LaTeX pasted from outside without its mode switch (trimModeShiftCommand): `\[..\]`, `\(..\)`, `$$..$$`, `$..$`,
/// and the math, displaymath and equation environments.
pub fn without_mode_switch(s: &str) -> &str {
    const SWITCHES: &[(&str, &str)] = &[
        ("\\[", "\\]"),
        ("\\(", "\\)"),
        ("$$", "$$"),
        ("$", "$"),
        ("\\begin{math}", "\\end{math}"),
        ("\\begin{displaymath}", "\\end{displaymath}"),
        ("\\begin{equation}", "\\end{equation}"),
        ("\\begin{equation*}", "\\end{equation*}"),
    ];
    let t = s.trim();
    for (open, close) in SWITCHES {
        if t.len() >= open.len() + close.len() && t.starts_with(open) && t.ends_with(close) {
            return &t[open.len()..t.len() - close.len()];
        }
    }
    s
}

/// The spelling of ≌ and ∽ the user writes (the exam-zh setting): \cong for ≌, \sim for ∽, \ncong and \nsim their
/// negations, \cong* for ≌, \sim* for ∼; the rows store \backcong and \backsim.
pub fn exam_zh_to_stored(latex: &str) -> String {
    static FROM: OnceLock<Regex> = OnceLock::new();
    let from = re(&FROM, r"\\(cong|sim)\s*\*|\\(ncong|nsim|cong|sim)");
    replace_names(latex, from, &[2], |c| match (c.get(1), c.get(2)) {
        (Some(starred), _) if starred.as_str() == "cong" => "\\backcong",
        (Some(_), _) => "\\sim",
        (None, Some(bare)) => match bare.as_str() {
            "cong" => "\\backcong",
            "sim" => "\\backsim",
            "ncong" => "\\not\\backcong",
            _ => "\\not\\backsim",
        },
        _ => unreachable!("one of the two names matched"),
    })
}

/// Stored LaTeX in exam-zh's spelling (what the user sees and copies with the setting on).
pub fn stored_to_exam_zh(latex: &str) -> String {
    static TO: OnceLock<Regex> = OnceLock::new();
    let to = re(
        &TO,
        r"\\not\s*(?:\{\s*\\(backcong|backsim)\s*\}|\\(backcong|backsim))|\\(backcong|backsim|ncong|nsim|cong|sim)",
    );
    replace_names(latex, to, &[2, 3], |c| {
        match (c.get(1).or(c.get(2)), c.get(3)) {
            (Some(negated), _) if negated.as_str() == "backcong" => "\\ncong",
            (Some(_), _) => "\\nsim",
            (None, Some(plain)) => match plain.as_str() {
                "backcong" => "\\cong",
                "backsim" => "\\sim",
                "ncong" => "≆",
                "nsim" => "≁",
                "cong" => "≅",
                _ => "\\sim*",
            },
            _ => unreachable!("a name matched"),
        }
    })
}

/// Names replaced where `pattern` matches, except where a name of the `bare` groups runs on into a letter (another
/// command); a new command name followed by a letter gets a space.
fn replace_names(
    latex: &str,
    pattern: &Regex,
    bare: &[usize],
    name: impl Fn(&Captures) -> &'static str,
) -> String {
    let mut out = String::new();
    let mut at = 0;
    let mut last = 0;
    while let Some(c) = pattern.captures_at(latex, at) {
        let whole = c.get(0).expect("a match");
        let runs_on = latex[whole.end()..].starts_with(|ch: char| ch.is_ascii_alphabetic());
        if runs_on && bare.iter().any(|&g| c.get(g).is_some()) {
            at = whole.start() + 1;
            continue;
        }
        let replacement = name(&c);
        out.push_str(&latex[last..whole.start()]);
        out.push_str(replacement);
        let command = replacement
            .strip_prefix('\\')
            .is_some_and(|n| !n.is_empty() && n.chars().all(|ch| ch.is_ascii_alphabetic()));
        if command && runs_on {
            out.push(' ');
        }
        last = whole.end();
        at = whole.end();
    }
    out.push_str(&latex[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_text_goes_into_text() {
        assert_eq!(stored("x=1且y", true), "x=1\\text{且}y");
        assert_eq!(stored("\\text{且 或}a", true), "\\text{且 或}a");
        assert_eq!(stored("\\mathrm{当 且}", true), "\\text{当且}");
    }

    #[test]
    fn paired_dollars_go() {
        assert_eq!(math_mode_source("$x$+\\text{$5}"), "x+\\text{$5}");
        assert_eq!(math_mode_source("a$b"), "a$b");
    }

    #[test]
    fn upright_constants_are_standard_latex() {
        assert_eq!(canonical_upright("\\differentialD x"), "\\mathrm{d}x");
        assert_eq!(canonical_upright("\\mathrm{dx}"), "\\mathrm{d}x");
        assert_eq!(canonical_upright("\\imaginaryIx"), "\\imaginaryIx");
    }

    #[test]
    fn exam_zh_spelling_both_ways() {
        assert_eq!(
            exam_zh_to_stored("a\\cong b\\sim* c"),
            "a\\backcong b\\sim c"
        );
        assert_eq!(exam_zh_to_stored("\\ncong x"), "\\not\\backcong x");
        assert_eq!(stored_to_exam_zh("a\\backcong b"), "a\\cong b");
        assert_eq!(
            stored_to_exam_zh("\\not\\backsim x\\sim y"),
            "\\nsim x\\sim* y"
        );
        assert_eq!(stored_to_exam_zh("\\backcong{}"), "\\cong{}");
    }

    #[test]
    fn a_mode_switch_around_a_paste_goes() {
        assert_eq!(without_mode_switch(" $x^2$ "), "x^2");
        assert_eq!(without_mode_switch("\\[a\\]"), "a");
        assert_eq!(without_mode_switch("a"), "a");
    }
}
