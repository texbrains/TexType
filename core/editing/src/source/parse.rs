//! The LaTeX source view's text read back into rows (latexSourceParse.ts): `$$..$$`, `\[..\]` and `equation` blocks are
//! display rows, `align` and `gather` blocks a row of lines (`aligned`, `gathered`), every other line an inline row in
//! the profile's wrapper (its text outside the math put in `\text{}`). A draft that does not read as rows, or has a
//! formula that is not complete, gets a preview with its open parts completed where one can be made.

use super::draft::{self, DraftError};
use super::format::{DisplayWrapper, InlineText, InlineWrapper, Profile};
use super::scan::{
    environment_token, escaped, split_rows, trim_latex, update_environments, wrap_environment,
};
use crate::rows::{DisplayStyle, RowMode, ALIGNMENT_MARKER};

/// A row read from the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRow {
    pub latex: String,
    pub mode: RowMode,
    pub display: DisplayStyle,
}

/// What a draft of the source reads as: its rows (none when it does not read as rows), why it is not complete, and
/// the formulas to preview meanwhile (None: no preview can be made).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub rows: Vec<ParsedRow>,
    pub error: Option<DraftError>,
    pub preview: Option<Vec<String>>,
}

/// Text outside the math with its braces escaped, in `\text{}`.
fn text_group(text: &str) -> String {
    let mut out = String::from("\\text{");
    for (i, c) in text.char_indices() {
        if (c == '{' || c == '}') && !escaped(text, i) {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('}');
    out
}

fn unescaped_dollar(s: &str, from: usize) -> Option<usize> {
    s[from..]
        .char_indices()
        .map(|(i, c)| (from + i, c))
        .find(|&(i, c)| c == '$' && !escaped(s, i))
        .map(|(i, _)| i)
}

/// A line of `$..$` math with text between (None: a `$` left open, or `$$` in it).
fn dollar_line(line: &str) -> Option<String> {
    let mut out = String::new();
    let mut cursor = 0;
    while cursor < line.len() {
        let Some(open) = unescaped_dollar(line, cursor) else {
            out.push_str(&text_group(&line[cursor..]));
            break;
        };
        if line.as_bytes().get(open + 1) == Some(&b'$') {
            return None;
        }
        if open > cursor {
            out.push_str(&text_group(&line[cursor..open]));
        }
        let close = unescaped_dollar(line, open + 1)?;
        out.push_str(trim_latex(&line[open + 1..close]));
        cursor = close + 1;
    }
    Some(out)
}

/// A line of `\(..\)` math with text between (None: a `\(` left open).
fn paren_line(line: &str) -> Option<String> {
    let mut out = String::new();
    let mut cursor = 0;
    while cursor < line.len() {
        let Some(open) = line[cursor..].find("\\(").map(|n| cursor + n) else {
            out.push_str(&text_group(&line[cursor..]));
            break;
        };
        if open > cursor {
            out.push_str(&text_group(&line[cursor..open]));
        }
        let close = line[open + 2..].find("\\)").map(|n| open + 2 + n)?;
        out.push_str(trim_latex(&line[open + 2..close]));
        cursor = close + 2;
    }
    Some(out)
}

/// An inline row's line in the profile's wrapper.
fn inline_line(line: &str, p: &Profile) -> Option<String> {
    if p.inline_text == InlineText::OutsideMath {
        return match p.inline {
            InlineWrapper::Paren => paren_line(line),
            InlineWrapper::Dollar => dollar_line(line),
        };
    }
    let t = line.trim();
    match p.inline {
        InlineWrapper::Paren => t
            .strip_prefix("\\(")
            .and_then(|r| r.strip_suffix("\\)"))
            .map(|m| trim_latex(m).to_string()),
        InlineWrapper::Dollar => (t.len() >= 2 && !t.starts_with("$$") && !t.ends_with("$$"))
            .then(|| t.strip_prefix('$').and_then(|r| r.strip_suffix('$')))
            .flatten()
            .map(|m| trim_latex(m).to_string()),
    }
}

/// A top-level `&` as an alignment marker.
fn alignment_markers(row: &str) -> String {
    let mut out = String::new();
    let mut braces = 0usize;
    let mut environments: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < row.len() {
        if let Some(t) = environment_token(row, i) {
            out.push_str(&row[i..t.end]);
            i = t.end;
            update_environments(&mut environments, &t);
            continue;
        }
        let c = row[i..].chars().next().expect("a character");
        if c == '{' && !escaped(row, i) {
            braces += 1;
        } else if c == '}' && !escaped(row, i) {
            braces = braces.saturating_sub(1);
        }
        if c == '&' && !escaped(row, i) && braces == 0 && environments.is_empty() {
            out.push_str(ALIGNMENT_MARKER);
        } else {
            out.push(c);
        }
        i += c.len_utf8();
    }
    out
}

/// An `align` or `gather` block's body as the row of lines the rows keep.
fn lines_row(body: &str, align: bool) -> String {
    let rows: Vec<String> = split_rows(body)
        .iter()
        .map(|r| {
            if align {
                alignment_markers(r)
            } else {
                r.replace(ALIGNMENT_MARKER, "")
            }
        })
        .collect();
    let last = rows.len().saturating_sub(1);
    let content: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            if i < last {
                format!("{r} \\\\")
            } else {
                r.clone()
            }
        })
        .collect();
    wrap_environment(
        if align { "aligned" } else { "gathered" },
        &content.join("\n"),
    )
}

const BLOCKS: [&str; 6] = [
    "equation",
    "equation*",
    "align",
    "align*",
    "gather",
    "gather*",
];

/// The display style the profile writes a display row in.
fn profile_display(p: &Profile) -> DisplayStyle {
    match p.display {
        DisplayWrapper::DoubleDollar => DisplayStyle::DoubleDollar,
        DisplayWrapper::Bracket => DisplayStyle::Bracket,
        DisplayWrapper::Equation if p.numbered => DisplayStyle::Equation,
        DisplayWrapper::Equation => DisplayStyle::EquationStar,
    }
}

/// The source's rows (None: a block left open, or a line in no wrapper).
fn source_rows(source: &str, p: &Profile) -> Option<Vec<ParsedRow>> {
    let lines: Vec<&str> = source.split('\n').collect();
    let until = |start: usize, closing: &dyn Fn(&str) -> bool| {
        (start..lines.len()).find(|&i| closing(lines[i].trim()))
    };
    let display = |latex: String, display| ParsedRow {
        latex,
        mode: RowMode::Display,
        display,
    };
    let mut rows = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim();
        if t.is_empty() {
            i += 1;
            continue;
        }
        let wrapped = |open: &str, close: &str| {
            (t.len() > open.len() + close.len() && t.starts_with(open) && t.ends_with(close))
                .then(|| trim_latex(&t[open.len()..t.len() - close.len()]).to_string())
        };
        if let Some(body) = wrapped("$$", "$$") {
            rows.push(display(body, DisplayStyle::DoubleDollar));
        } else if let Some(body) = wrapped("\\[", "\\]") {
            rows.push(display(body, DisplayStyle::Bracket));
        } else if t == "$$" || t == "\\[" {
            let (close, style) = if t == "$$" {
                ("$$", DisplayStyle::DoubleDollar)
            } else {
                ("\\]", DisplayStyle::Bracket)
            };
            let end = until(i + 1, &|l| l == close)?;
            rows.push(display(
                trim_latex(&lines[i + 1..end].join("\n")).to_string(),
                style,
            ));
            i = end;
        } else if let Some(name) = environment_token(t, 0)
            .filter(|e| e.begin && BLOCKS.contains(&e.name))
            .map(|e| e.name)
        {
            let close = format!("\\end{{{name}}}");
            let end = until(i, &|l| l.ends_with(&close))?;
            let block = lines[i..=end].join("\n");
            let open = format!("\\begin{{{name}}}");
            let body = block.trim().strip_prefix(&open)?.strip_suffix(&close)?;
            if body.contains(&open) || body.contains(&close) {
                return None;
            }
            let body = trim_latex(body).to_string();
            rows.push(match name {
                "equation" => display(body, DisplayStyle::Equation),
                "equation*" => display(body, DisplayStyle::EquationStar),
                _ => display(
                    lines_row(&body, name.starts_with("align")),
                    DisplayStyle::Default,
                ),
            });
            i = end;
        } else {
            rows.push(ParsedRow {
                latex: inline_line(lines[i], p)?,
                mode: RowMode::Inline,
                display: DisplayStyle::Default,
            });
        }
        i += 1;
    }
    // a block in the profile's own wrapper follows the profile again; only another wrapper is the row's own choice
    let own = profile_display(p);
    for row in &mut rows {
        if row.mode == RowMode::Display && row.display == own {
            row.display = DisplayStyle::Default;
        }
    }
    (!rows.is_empty()).then_some(rows)
}

/// Each formula as it is when complete, else its preview (None when one has none).
fn previews(values: &[String]) -> Option<Vec<String>> {
    values
        .iter()
        .map(|v| match draft::validate(v) {
            None => Some(v.clone()),
            Some(_) => draft::preview(v),
        })
        .collect()
}

/// Unwrapped source: one whole environment, or a formula a line.
fn raw_values(source: &str) -> Vec<String> {
    let t = trim_latex(source);
    if crate::rows::single_environment(t) {
        return vec![t.to_string()];
    }
    t.split('\n')
        .map(trim_latex)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// The source's text read as rows (parseUniversalLatexSourceDraft).
pub fn parse(source: &str, p: &Profile) -> Draft {
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    if source.trim().is_empty() {
        return Draft {
            rows: vec![ParsedRow {
                latex: String::new(),
                mode: RowMode::Display,
                display: DisplayStyle::Default,
            }],
            error: None,
            preview: None,
        };
    }
    let Some(rows) = source_rows(&source, p) else {
        let raw = raw_values(&source);
        return Draft {
            rows: Vec::new(),
            error: Some("incomplete-format-wrapper"),
            preview: (!raw.is_empty()).then(|| previews(&raw)).flatten(),
        };
    };
    let error = rows.iter().find_map(|r| draft::validate(&r.latex));
    let preview =
        error.and_then(|_| previews(&rows.iter().map(|r| r.latex.clone()).collect::<Vec<_>>()));
    Draft {
        rows,
        error,
        preview,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn latex(d: &Draft) -> Vec<&str> {
        d.rows.iter().map(|r| r.latex.as_str()).collect()
    }

    #[test]
    fn blocks_and_lines_read_as_rows() {
        let p = Profile::default();
        let d = parse("$$\nx^2\n$$\n\n\\[ a \\]\n\n面积 $S=1$ 平方\n\n\\begin{align*}\na &= b \\\\\nc &= d\n\\end{align*}", &p);
        assert_eq!(d.error, None);
        assert_eq!(latex(&d)[0], "x^2");
        assert_eq!(d.rows[0].display, DisplayStyle::Default);
        assert_eq!(d.rows[1].display, DisplayStyle::Bracket);
        assert_eq!(latex(&d)[2], "\\text{面积 }S=1\\text{ 平方}");
        assert_eq!(d.rows[2].mode, RowMode::Inline);
        assert_eq!(
            latex(&d)[3],
            format!("\\begin{{aligned}}\na {ALIGNMENT_MARKER}= b \\\\\nc {ALIGNMENT_MARKER}= d\n\\end{{aligned}}")
        );
    }

    #[test]
    fn an_empty_source_is_one_empty_row() {
        assert_eq!(latex(&parse("  \n", &Profile::default())), vec![""]);
    }

    #[test]
    fn an_incomplete_formula_previews_and_an_open_block_has_no_rows() {
        let p = Profile::default();
        let d = parse("$$\n\\frac{a\n$$", &p);
        assert_eq!(d.error, Some("unbalanced-group"));
        assert_eq!(
            d.preview,
            Some(vec!["\\frac{a}{\\placeholder{}}".to_string()])
        );
        let open = parse("$$\nx", &p);
        assert!(open.rows.is_empty());
        assert_eq!(open.error, Some("incomplete-format-wrapper"));
        let unclosed = parse("\\begin{equation}\n\\begin{matrix}", &p);
        assert_eq!(unclosed.error, Some("incomplete-format-wrapper"));
    }

    #[test]
    fn a_space_last_in_a_formula_is_kept_whole() {
        // `\ ` at the end is a complete formula, read back with its space, in every wrapper
        let p = Profile::default();
        for source in [
            "$a\\ $",
            "$$a\\ $$",
            "\\[ a\\ \\]",
            "$$\na\\ \n$$",
            "\\begin{equation}\na\\ \n\\end{equation}",
        ] {
            let d = parse(source, &p);
            assert_eq!(d.error, None, "{source}");
            assert_eq!(latex(&d), ["a\\ "], "{source}");
        }
    }
}
