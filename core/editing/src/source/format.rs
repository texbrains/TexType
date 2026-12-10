//! Rows written as LaTeX source for the user (LatexCopyService.ts, latexFormatProfile.ts, portableBoldLatex.ts,
//! latexSourceEditorSupport.ts): each row in the profile's wrapper (inline `$..$` with its text outside, display
//! `$$..$$`, `\[..\]` or `equation`), a row that breaks into lines in the profile's multi-line environment; then
//! indented by structure, bold spelled as other programs read it, and ≌/∽ in the user's spelling.

use super::normalize::{canonical_upright, stored_to_exam_zh};
use super::scan::{
    atom_end, command_end, environment_token, escaped, group_end, skip_whitespace, split_rows,
    trim_latex,
};
use super::scan::{update_environments, wrap_environment};
use crate::rows::ALIGNMENT_MARKER;
use crate::rows::{DisplayStyle, RowMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineWrapper {
    Dollar,
    Paren,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineText {
    /// `\text{..}` stays inside the math
    TextCommand,
    /// a top-level `\text{..}` is written as running text between the math
    OutsideMath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayWrapper {
    DoubleDollar,
    Bracket,
    Equation,
}

/// How rows are written as LaTeX source (LatexFormatProfile); the default writes inline rows as `$..$` with their
/// text outside, display rows as `$$..$$`, several lines in `gather*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub inline: InlineWrapper,
    pub inline_text: InlineText,
    pub display: DisplayWrapper,
    pub numbered: bool,
    /// lines written in `align` (else `gather`)
    pub align: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            inline: InlineWrapper::Dollar,
            inline_text: InlineText::OutsideMath,
            display: DisplayWrapper::DoubleDollar,
            numbered: false,
            align: false,
        }
    }
}

/// A row to write: its LaTeX and how it is set.
pub struct SourceRow<'a> {
    pub latex: &'a str,
    pub mode: RowMode,
    pub display: DisplayStyle,
}

/// A top-level `&` outside environments and braces, dropped (gather has one column).
fn without_top_level_tabs(latex: &str) -> String {
    let mut out = String::new();
    let mut braces = 0usize;
    let mut environments: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < latex.len() {
        if let Some(t) = environment_token(latex, i) {
            out.push_str(&latex[i..t.end]);
            i = t.end;
            update_environments(&mut environments, &t);
            continue;
        }
        let c = latex[i..].chars().next().expect("a character");
        if c == '{' && !escaped(latex, i) {
            braces += 1;
        } else if c == '}' && !escaped(latex, i) {
            braces = braces.saturating_sub(1);
        }
        if !(c == '&' && !escaped(latex, i) && braces == 0 && environments.is_empty()) {
            out.push(c);
        }
        i += c.len_utf8();
    }
    trim_latex(&squeeze_spaces(&out)).to_string()
}

/// Runs of two or more whitespace characters as one space.
fn squeeze_spaces(s: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    for c in s.chars() {
        if c.is_whitespace() {
            run.push(c);
            continue;
        }
        if run.chars().count() >= 2 {
            out.push(' ');
        } else {
            out.push_str(&run);
        }
        run.clear();
        out.push(c);
    }
    if run.chars().count() >= 2 {
        out.push(' ');
    } else {
        out.push_str(&run);
    }
    out
}

/// A formula's lines, each ended by `\\` but the last; alignment markers kept as `&` (align) or dropped.
fn format_lines(lines: &[String], align: bool) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let content = if align {
                line.replace(ALIGNMENT_MARKER, "&")
            } else {
                without_top_level_tabs(&line.replace(ALIGNMENT_MARKER, ""))
            };
            if i + 1 < lines.len() {
                format!("{content} \\\\")
            } else {
                content
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A part of an inline row: math, or text written outside the math.
enum Segment {
    Math(String),
    Text(String),
}

fn push_segment(segments: &mut Vec<Segment>, text: bool, value: &str) {
    if value.is_empty() {
        return;
    }
    match (segments.last_mut(), text) {
        (Some(Segment::Text(t)), true) | (Some(Segment::Math(t)), false) => t.push_str(value),
        _ => segments.push(if text {
            Segment::Text(value.into())
        } else {
            Segment::Math(value.into())
        }),
    }
}

/// An inline row's top-level `\text{..}` groups apart from its math (splitTopLevelTextSegments). An infix fraction
/// takes the whole group: the row stays one piece of math.
fn text_segments(latex: &str) -> Vec<Segment> {
    let b = latex.as_bytes();
    let mut segments = Vec::new();
    let mut environments: Vec<&str> = Vec::new();
    let mut math = String::new();
    let (mut braces, mut fences) = (0usize, 0usize);
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && !escaped(latex, i) {
            let end = latex[i..].find('\n').map_or(latex.len(), |n| i + n + 1);
            math.push_str(&latex[i..end]);
            i = end;
            continue;
        }
        if let Some(t) = environment_token(latex, i) {
            math.push_str(&latex[i..t.end]);
            i = t.end;
            update_environments(&mut environments, &t);
            continue;
        }
        let top = braces == 0 && fences == 0 && environments.is_empty();
        if top && !escaped(latex, i) && latex[i..].starts_with("\\text") {
            let open = skip_whitespace(latex, i + "\\text".len());
            if b.get(open) == Some(&b'{') {
                if let Some(end) = group_end(latex, open, b'{', b'}') {
                    let after = skip_whitespace(latex, end);
                    if !matches!(b.get(after), Some(b'_' | b'^')) {
                        push_segment(&mut segments, false, &std::mem::take(&mut math));
                        push_segment(&mut segments, true, &latex[open + 1..end - 1]);
                        i = end;
                        continue;
                    }
                }
            }
        }
        if b[i] == b'\\' && !escaped(latex, i) {
            let end = command_end(latex, i);
            let command = &latex[i + 1..end];
            const INFIX: &[&str] = &[
                "over",
                "atop",
                "choose",
                "brace",
                "brack",
                "above",
                "overwithdelims",
                "atopwithdelims",
                "abovewithdelims",
            ];
            if top && INFIX.contains(&command) {
                return vec![Segment::Math(latex.to_string())];
            }
            if command == "left" || command == "mleft" {
                fences += 1;
            }
            if command == "right" || command == "mright" {
                fences = fences.saturating_sub(1);
            }
            // an unbraced argument is part of its command
            let end = atom_end(latex, i, 0).unwrap_or(end);
            math.push_str(&latex[i..end]);
            i = end;
            continue;
        }
        if (b[i] == b'_' || b[i] == b'^') && !escaped(latex, i) {
            if let Some(end) = atom_end(latex, i + 1, 0) {
                math.push_str(&latex[i..end]);
                i = end;
                continue;
            }
        }
        if b[i] == b'{' && !escaped(latex, i) {
            braces += 1;
        } else if b[i] == b'}' && !escaped(latex, i) {
            braces = braces.saturating_sub(1);
        }
        let c = latex[i..].chars().next().expect("a character");
        math.push(c);
        i += c.len_utf8();
    }
    push_segment(&mut segments, false, &math);
    segments
}

fn wrap_inline(latex: &str, p: &Profile) -> String {
    match p.inline {
        InlineWrapper::Paren => format!("\\({latex}\\)"),
        InlineWrapper::Dollar => format!("${latex}$"),
    }
}

/// A row that breaks into lines by itself (a whole `aligned` or `gathered`): its environment's lines.
fn internal_lines(latex: &str) -> Option<Vec<String>> {
    let t = trim_latex(latex);
    for env in ["aligned", "gathered"] {
        let open = format!("\\begin{{{env}}}");
        let close = format!("\\end{{{env}}}");
        if t.starts_with(&open) && t.ends_with(&close) && t.len() >= open.len() + close.len() {
            let rows = split_rows(&t[open.len()..t.len() - close.len()]);
            return (!rows.is_empty()).then_some(rows);
        }
    }
    None
}

fn display_row(latex: &str, style: DisplayStyle, p: &Profile) -> String {
    let style = match style {
        DisplayStyle::Default => match p.display {
            DisplayWrapper::Bracket => DisplayStyle::Bracket,
            DisplayWrapper::Equation if p.numbered => DisplayStyle::Equation,
            DisplayWrapper::Equation => DisplayStyle::EquationStar,
            DisplayWrapper::DoubleDollar => DisplayStyle::DoubleDollar,
        },
        s => s,
    };
    match style {
        DisplayStyle::Bracket => format!("\\[\n{latex}\n\\]"),
        DisplayStyle::Equation => wrap_environment("equation", latex),
        DisplayStyle::EquationStar => wrap_environment("equation*", latex),
        _ => format!("$$\n{latex}\n$$"),
    }
}

fn multiline_environment(p: &Profile) -> String {
    let name = if p.align { "align" } else { "gather" };
    if p.numbered {
        name.to_string()
    } else {
        format!("{name}*")
    }
}

/// The rows as LaTeX source (formatFormulaLinesUniversal): each non-empty row in its wrapper, blocks apart by a blank
/// line.
pub fn format_rows(rows: &[SourceRow], p: &Profile) -> String {
    let blocks: Vec<String> = rows
        .iter()
        .filter_map(|row| {
            let normalized =
                canonical_upright(&row.latex.replace("\r\n", "\n").replace('\r', "\n"));
            let normalized = trim_latex(&normalized);
            if normalized.is_empty() {
                return None;
            }
            if let Some(lines) = internal_lines(normalized) {
                return Some(wrap_environment(
                    &multiline_environment(p),
                    &format_lines(&lines, p.align),
                ));
            }
            let plain = normalized.replace(ALIGNMENT_MARKER, "");
            Some(match row.mode {
                RowMode::Inline if p.inline_text == InlineText::OutsideMath => {
                    text_segments(&plain)
                        .into_iter()
                        .map(|s| match s {
                            Segment::Text(t) => t,
                            Segment::Math(m) if m.trim().is_empty() => String::new(),
                            Segment::Math(m) => wrap_inline(trim_latex(&m), p),
                        })
                        .collect()
                }
                RowMode::Inline => wrap_inline(&plain, p),
                RowMode::Display => display_row(&plain, row.display, p),
            })
        })
        .collect();
    blocks.join("\n\n")
}

/// A part of a row as LaTeX source (formatFormulaSelectionUniversal): the whole row as `format_rows` writes it; a part
/// of a row with lines keeps the multi-line environment.
pub fn format_selection(row: &SourceRow, selected: &str, whole: bool, p: &Profile) -> String {
    if whole {
        return format_rows(std::slice::from_ref(row), p);
    }
    let selected = canonical_upright(&selected.replace("\r\n", "\n").replace('\r', "\n"));
    let selected = trim_latex(&selected);
    if selected.is_empty() {
        return String::new();
    }
    let original = canonical_upright(&row.latex.replace("\r\n", "\n").replace('\r', "\n"));
    if internal_lines(&original).is_some() {
        let lines = split_rows(selected);
        let lines = if lines.is_empty() {
            vec![selected.to_string()]
        } else {
            lines
        };
        return wrap_environment(&multiline_environment(p), &format_lines(&lines, p.align));
    }
    format_rows(
        &[SourceRow {
            latex: selected,
            mode: row.mode,
            display: row.display,
        }],
        p,
    )
}

/// The end (index of the closing brace) of a group opening at `open`; a backslash takes the character after it.
fn bold_group_end(s: &str, open: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut depth = 0;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Bold math as other programs read it (toPortableBoldLatex): `\mathbfit` and `\bm` written `\boldsymbol` (a capital
/// Greek letter kept italic with `\mathit` inside), the innermost of nested bold commands deciding.
pub fn portable_bold(source: &str) -> String {
    let has = |name: &str| {
        source
            .match_indices(name)
            .any(|(i, _)| !source[i + name.len()..].starts_with(|c: char| c.is_ascii_alphabetic()))
    };
    if !has("\\mathbfit") && !has("\\bm") {
        return source.to_string();
    }
    let upright_greek = |text: &str| {
        const NAMES: &[&str] = &[
            "Gamma", "Delta", "Theta", "Lambda", "Xi", "Pi", "Sigma", "Upsilon", "Phi", "Psi",
            "Omega",
        ];
        NAMES.iter().any(|n| {
            [format!("\\{n}"), format!("\\var{n}")].iter().any(|w| {
                text.match_indices(w.as_str()).any(|(i, _)| {
                    !text[i + w.len()..].starts_with(|c: char| c.is_ascii_alphabetic())
                })
            })
        })
    };
    let single_group = |text: &str, name: &str| -> Option<String> {
        let prefix = format!("\\{name}{{");
        let rest = text.strip_prefix(&prefix)?;
        let end = bold_group_end(text, prefix.len() - 1)?;
        (end == text.len() - 1).then(|| rest[..rest.len() - 1].to_string())
    };
    let b = source.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' {
            let c = source[i..].chars().next().expect("a character");
            out.push(c);
            i += c.len_utf8();
            continue;
        }
        let letters = b[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
        if letters == 0 {
            // an escaped character (\{, \\) is one unit
            let next = source[i + 1..].chars().next().map_or(0, char::len_utf8);
            out.push_str(&source[i..i + 1 + next]);
            i += 1 + next;
            continue;
        }
        let name = &source[i + 1..i + 1 + letters];
        let after = i + 1 + letters;
        if !matches!(name, "mathbfit" | "bm" | "boldsymbol" | "mathbf") {
            out.push('\\');
            out.push_str(name);
            i = after;
            continue;
        }
        let open = after + b[after..].iter().take_while(|&&c| c == b' ').count();
        let end = (b.get(open) == Some(&b'{'))
            .then(|| bold_group_end(source, open))
            .flatten();
        let Some(end) = end else {
            // an unbraced argument takes one token either way
            out.push_str(if matches!(name, "mathbfit" | "bm") {
                "\\boldsymbol"
            } else {
                &source[i..after]
            });
            i = after;
            continue;
        };
        let argument = portable_bold(&source[open + 1..end]);
        out.push_str(&if single_group(&argument, "boldsymbol").is_some() {
            argument
        } else if name == "mathbf" {
            format!("\\mathbf{{{argument}}}")
        } else if name == "mathbfit" && upright_greek(&argument) {
            format!("\\boldsymbol{{\\mathit{{{argument}}}}}")
        } else {
            format!("\\boldsymbol{{{argument}}}")
        });
        i = end + 1;
    }
    out
}

/// What a line's code closes at its start: `\]`, `\end{..}`s, `}`s (an open `$$` closed by a `$$` line).
fn leading_closings(code: &str, dollar_open: bool) -> usize {
    let mut rest = code.trim_start();
    if dollar_open && rest == "$$" {
        return 1;
    }
    let mut closing = 0;
    if let Some(r) = rest.strip_prefix("\\]") {
        closing += 1;
        rest = r.trim_start();
    }
    while let Some(r) = rest.strip_prefix("\\end{") {
        let letters = r.bytes().take_while(u8::is_ascii_alphabetic).count();
        let star = usize::from(r.as_bytes().get(letters) == Some(&b'*'));
        if letters == 0 || r.as_bytes().get(letters + star) != Some(&b'}') {
            break;
        }
        closing += 1;
        rest = r[letters + star + 1..].trim_start();
    }
    while let Some(r) = rest.strip_prefix('}') {
        closing += 1;
        rest = r.trim_start();
    }
    closing
}

/// The structure depth after a line's code.
fn scan_structure(code: &str, depth: &mut usize, dollar_open: &mut bool) {
    let t = code.trim();
    match t {
        "" => {}
        "$$" if *dollar_open => {
            *depth = depth.saturating_sub(1);
            *dollar_open = false;
        }
        "$$" => {
            *depth += 1;
            *dollar_open = true;
        }
        "\\[" => *depth += 1,
        "\\]" => *depth = depth.saturating_sub(1),
        _ => {
            let mut delta = 0i64;
            for (i, _) in t.match_indices('\\') {
                if escaped(t, i) {
                    continue;
                }
                for (word, d) in [("begin{", 1), ("end{", -1)] {
                    if let Some(r) = t[i + 1..].strip_prefix(word) {
                        let letters = r.bytes().take_while(u8::is_ascii_alphabetic).count();
                        let star = usize::from(r.as_bytes().get(letters) == Some(&b'*'));
                        if letters > 0 && r.as_bytes().get(letters + star) == Some(&b'}') {
                            delta += d;
                        }
                    }
                }
            }
            for (i, c) in t.char_indices() {
                if escaped(t, i) {
                    continue;
                }
                match c {
                    '{' => delta += 1,
                    '}' => delta -= 1,
                    _ => {}
                }
            }
            *depth = (*depth as i64 + delta).max(0) as usize;
        }
    }
}

/// The code of a line before its comment.
fn before_comment(line: &str) -> &str {
    line.char_indices()
        .find(|&(i, c)| c == '%' && !escaped(line, i))
        .map_or(line, |(i, _)| &line[..i])
}

/// LaTeX source indented by structure, two spaces a level (formatLatexSourceForEditor); blank lines empty.
pub fn indent(source: &str) -> String {
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    let (mut depth, mut dollar_open) = (0usize, false);
    normalized
        .split('\n')
        .map(|raw| {
            if raw.trim().is_empty() {
                return String::new();
            }
            let content = raw.trim_start();
            let code = before_comment(content);
            let level = depth.saturating_sub(leading_closings(code, dollar_open));
            scan_structure(code, &mut depth, &mut dollar_open);
            format!("{}{content}", "  ".repeat(level))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The level a line of the source is indented to after the source above it (latexIndentationAt): the structure open
/// there, less what the line closes first.
pub fn line_level(before: &str, line: &str) -> usize {
    let (mut depth, mut dollar_open) = (0usize, false);
    for raw in before.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        scan_structure(before_comment(raw), &mut depth, &mut dollar_open);
    }
    depth.saturating_sub(leading_closings(
        before_comment(line.trim_start()),
        dollar_open,
    ))
}

/// Source as the user gets it (a copy as text): indented, bold spelled for other programs, ≌/∽ in exam-zh's spelling
/// when the setting is on.
pub fn for_user(source: &str, exam_zh: bool) -> String {
    let text = portable_bold(&indent(source));
    if exam_zh {
        stored_to_exam_zh(&text)
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(latex: &str) -> SourceRow<'_> {
        SourceRow {
            latex,
            mode: RowMode::Display,
            display: DisplayStyle::Default,
        }
    }

    #[test]
    fn rows_in_their_wrappers() {
        let p = Profile::default();
        assert_eq!(format_rows(&[display("x^2")], &p), "$$\nx^2\n$$");
        let inline = SourceRow {
            latex: "x=1\\text{ 且 }y",
            mode: RowMode::Inline,
            display: DisplayStyle::Default,
        };
        assert_eq!(format_rows(&[inline], &p), "$x=1$ 且 $y$");
        assert_eq!(
            format_rows(&[display("\\begin{aligned}a&=b\\\\c&=d\\end{aligned}")], &p),
            "\\begin{gather*}\na=b \\\\\nc=d\n\\end{gather*}"
        );
    }

    #[test]
    fn bold_for_other_programs() {
        assert_eq!(
            portable_bold("\\mathbfit{x}+\\bm y"),
            "\\boldsymbol{x}+\\boldsymbol y"
        );
        assert_eq!(
            portable_bold("\\mathbfit{\\Gamma}"),
            "\\boldsymbol{\\mathit{\\Gamma}}"
        );
        assert_eq!(portable_bold("\\mathbf{x}"), "\\mathbf{x}");
    }

    #[test]
    fn source_indented_by_structure() {
        assert_eq!(
            indent("$$\n\\begin{matrix}\na\n\\end{matrix}\n$$"),
            "$$\n  \\begin{matrix}\n    a\n  \\end{matrix}\n$$"
        );
    }

    #[test]
    fn a_new_line_is_indented_by_what_is_open_above() {
        assert_eq!(line_level("$$\n\\begin{matrix}\n", "a"), 2);
        assert_eq!(line_level("$$\n\\begin{matrix}\n  a\n", "\\end{matrix}"), 1);
        assert_eq!(line_level("$$\n  x\n", "$$"), 0);
    }
}
