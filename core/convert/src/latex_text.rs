//! LaTeX written in a document's text: the formulas between `$...$`, `\(...\)` (inline) and `$$...$$`, `\[...\]`
//! (display) in one paragraph's text, and a formula's LaTeX written back as such text (where the rules come from:
//! docs/SOURCES.md). `$$` is read before `$`; a delimiter after an odd number of backslashes is text; an
//! inline formula ends at its line; nothing crosses a table cell's end (Word's `\a`); a match whose content holds
//! another opening delimiter outside braces is not a formula (`\(a $b\)`); an empty one is skipped. Dollar signs
//! used for money are read as delimiters when two of them stand on one line, as in LaTeX itself (`\$5` is text).

/// One formula found in a text. Positions count UTF-16 code units, as Word counts a paragraph's characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub latex: String,
    pub display: bool,
}

/// The formulas in one paragraph's text, in order.
pub fn find(text: &str) -> Vec<Found> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let Some(delimiter) = opening(&chars, index) else {
            index += 1;
            continue;
        };
        let content = index + delimiter.open.len();
        let Some(close) = closing(&chars, content, &delimiter) else {
            index += delimiter.open.len();
            continue;
        };
        if holds_opening(&chars, content, close) {
            index += delimiter.open.len();
            continue;
        }
        let end = close + delimiter.close.len();
        let latex: String = chars[content..close]
            .iter()
            .collect::<String>()
            .trim()
            .to_owned();
        if !latex.is_empty() {
            found.push(Found {
                start: utf16(&chars[..index]),
                end: utf16(&chars[..end]),
                latex,
                display: delimiter.display,
            });
        }
        index = end;
    }
    found
}

/// A formula's LaTeX as text in a document: `$...$` inline, `$$...$$` display.
pub fn written(latex: &str, display: bool) -> String {
    if display {
        format!("$${latex}$$")
    } else {
        format!("${latex}$")
    }
}

struct Delimiter {
    open: &'static [char],
    close: &'static [char],
    display: bool,
}

const DISPLAY_DOLLAR: Delimiter = Delimiter {
    open: &['$', '$'],
    close: &['$', '$'],
    display: true,
};
const DOLLAR: Delimiter = Delimiter {
    open: &['$'],
    close: &['$'],
    display: false,
};
const PARENTHESIS: Delimiter = Delimiter {
    open: &['\\', '('],
    close: &['\\', ')'],
    display: false,
};
const BRACKET: Delimiter = Delimiter {
    open: &['\\', '['],
    close: &['\\', ']'],
    display: true,
};

/// Word's mark for the end of a table cell, and a character no text holds.
fn boundary(c: char) -> bool {
    c == '\u{7}' || c == '\0'
}

fn opening(chars: &[char], index: usize) -> Option<Delimiter> {
    if boundary(chars[index]) || escaped(chars, index) {
        return None;
    }
    [DISPLAY_DOLLAR, DOLLAR, PARENTHESIS, BRACKET]
        .into_iter()
        .find(|d| at(chars, index, d.open))
}

fn closing(chars: &[char], start: usize, delimiter: &Delimiter) -> Option<usize> {
    let mut index = start;
    while index + delimiter.close.len() <= chars.len() {
        let c = chars[index];
        // Word's line ends: paragraph mark, manual line break (vertical tab), and plain ones
        if boundary(c) || !delimiter.display && matches!(c, '\r' | '\n' | '\u{b}') {
            return None;
        }
        if at(chars, index, delimiter.close) && !escaped(chars, index) {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn holds_opening(chars: &[char], start: usize, end: usize) -> bool {
    let (mut depth, mut comment) = (0usize, false);
    for index in start..end {
        let c = chars[index];
        if comment {
            comment = !matches!(c, '\r' | '\n' | '\u{b}');
            continue;
        }
        let plain = !escaped(chars, index);
        match c {
            '%' if plain => comment = true,
            '{' if plain => depth += 1,
            '}' if plain => depth = depth.saturating_sub(1),
            _ if depth == 0 && opening(chars, index).is_some() => return true,
            _ => {}
        }
    }
    false
}

fn at(chars: &[char], index: usize, pattern: &[char]) -> bool {
    chars.get(index..index + pattern.len()) == Some(pattern)
}

fn escaped(chars: &[char], index: usize) -> bool {
    chars[..index]
        .iter()
        .rev()
        .take_while(|&&c| c == '\\')
        .count()
        % 2
        == 1
}

fn utf16(chars: &[char]) -> usize {
    chars.iter().map(|c| c.len_utf16()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn latex(text: &str) -> Vec<(String, bool)> {
        find(text)
            .into_iter()
            .map(|f| (f.latex, f.display))
            .collect()
    }

    #[test]
    fn the_four_delimiters_are_found() {
        assert_eq!(
            latex(r"a $x^2$ b \(y\) c $$\frac12$$ d \[z\]"),
            [
                ("x^2".into(), false),
                ("y".into(), false),
                (r"\frac12".into(), true),
                ("z".into(), true)
            ]
        );
    }

    #[test]
    fn positions_count_as_word_counts_characters() {
        let found = find("x\u{1D465} $a$");
        // the mathematical italic x is two UTF-16 units
        assert_eq!((found[0].start, found[0].end), (4, 7));
        let found = find("$$a$$");
        assert_eq!((found[0].start, found[0].end), (0, 5));
    }

    #[test]
    fn text_that_only_looks_like_a_formula_is_left() {
        assert!(latex(r"price \$5 and \$6").is_empty());
        assert!(
            latex("$a\rb$").is_empty(),
            "an inline formula ends at its line"
        );
        assert!(
            latex("$a\u{7}b$").is_empty(),
            "nothing crosses a table cell's end"
        );
        assert!(latex("$  $").is_empty());
        assert!(
            latex(r"\(a $b\)").is_empty(),
            "a match holding another opening delimiter"
        );
        assert_eq!(
            latex("$5 and $x"),
            [("5 and".into(), false)],
            "as LaTeX reads it"
        );
        assert_eq!(latex(r"$\text{\$}x$"), [(r"\text{\$}x".into(), false)]);
        assert_eq!(
            latex("$$a\u{b}+b$$"),
            [("a\u{b}+b".into(), true)],
            "a display formula may run over a manual line break"
        );
    }

    #[test]
    fn a_formula_is_written_back_with_its_delimiters() {
        assert_eq!(written("x", false), "$x$");
        assert_eq!(written("x", true), "$$x$$");
    }
}
