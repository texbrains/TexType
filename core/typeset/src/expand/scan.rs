//! Reading LaTeX source as the TypeScript expansion did: whitespace as JavaScript's `\s`, control sequences as
//! `^\\(?:[A-Za-z@]+|.)`, brace groups, and the macro arguments built from them. Positions index a `char` slice.

use std::ops::Range;

/// JavaScript's `\s`.
pub(super) fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// A letter of a control word: `[A-Za-z@]`.
pub(super) fn is_name_char(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '@'
}

/// The first position from `index` on that is not whitespace.
pub(super) fn skip_space(source: &[char], mut index: usize) -> usize {
    while index < source.len() && is_space(source[index]) {
        index += 1;
    }
    index
}

/// The end of the control word `\name` at `index` (a backslash), if letters follow it.
pub(super) fn control_word_end(source: &[char], index: usize) -> Option<usize> {
    let mut end = index + 1;
    while end < source.len() && is_name_char(source[end]) {
        end += 1;
    }
    (end > index + 1).then_some(end)
}

/// The end of the control word or control symbol at `index` (a backslash); none when the backslash ends the source
/// or a line break follows it (a regex `.` matches neither).
pub(super) fn control_sequence_end(source: &[char], index: usize) -> Option<usize> {
    if let Some(end) = control_word_end(source, index) {
        return Some(end);
    }
    match source.get(index + 1) {
        Some('\n' | '\r' | '\u{2028}' | '\u{2029}') | None => None,
        Some(_) => Some(index + 2),
    }
}

/// Whether an odd number of backslashes stands right before `index`.
pub(super) fn is_escaped(source: &[char], index: usize) -> bool {
    source[..index]
        .iter()
        .rev()
        .take_while(|&&c| c == '\\')
        .count()
        % 2
        == 1
}

/// A macro argument: its text and the position after it.
pub(super) struct Argument {
    pub content: Range<usize>,
    pub end: usize,
}

/// The brace group at `start`, a backslash taking the next character with it.
pub(super) fn group_skipping_escapes(source: &[char], start: usize) -> Option<Argument> {
    if source.get(start) != Some(&'{') {
        return None;
    }
    let mut depth = 0i64;
    let mut index = start;
    while index < source.len() {
        match source[index] {
            '\\' => index += 1,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(Argument {
                        content: start + 1..index,
                        end: index + 1,
                    });
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// The brace group at `start`, a brace counting unless an odd run of backslashes precedes it.
fn group_unless_escaped(source: &[char], start: usize) -> Option<Argument> {
    if source.get(start) != Some(&'{') {
        return None;
    }
    let mut depth = 0i64;
    for index in start..source.len() {
        if is_escaped(source, index) {
            continue;
        }
        match source[index] {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(Argument {
                        content: start + 1..index,
                        end: index + 1,
                    });
                }
            }
            _ => {}
        }
    }
    None
}

/// The non-group argument at `position`: a control sequence or one character.
fn token_argument(source: &[char], position: usize) -> Option<Argument> {
    if source[position] == '\\' {
        let end = control_sequence_end(source, position)?;
        return Some(Argument {
            content: position..end,
            end,
        });
    }
    Some(Argument {
        content: position..position + 1,
        end: position + 1,
    })
}

/// A package macro's argument after `start` (the \braket rewrite): a group, a control sequence or one character.
pub(super) fn package_argument(source: &[char], start: usize) -> Option<Argument> {
    let position = skip_space(source, start);
    match source.get(position)? {
        '{' => group_skipping_escapes(source, position),
        _ => token_argument(source, position),
    }
}

/// A compatibility macro's argument after `start`: like `package_argument`, but its group reads escaped braces by
/// the backslashes before them.
pub(super) fn macro_argument(source: &[char], start: usize) -> Option<Argument> {
    let position = skip_space(source, start);
    match source.get(position)? {
        '{' => group_unless_escaped(source, position),
        _ => token_argument(source, position),
    }
}
