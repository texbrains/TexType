//! \braket in its two readings (normalizeFlexiblePackageLatexCommands in compatibility.ts): physics'
//! `\braket{a}{b}` and `\braket{a}`, and braket.sty's `\braket{a|b}`, whose bars stay as written.

use super::scan::{group_skipping_escapes, is_name_char, package_argument, skip_space};

const BRAKET: [char; 7] = ['\\', 'b', 'r', 'a', 'k', 'e', 't'];

/// The next `\braket` from `from` on that no letter continues.
fn find_braket(source: &[char], from: usize) -> Option<usize> {
    (from..source.len()).find(|&index| {
        source[index..].starts_with(&BRAKET)
            && !source
                .get(index + BRAKET.len())
                .is_some_and(|&c| is_name_char(c))
    })
}

/// Whether braket.sty's argument has a `|` of its own (not inside braces).
fn has_top_level_bar(text: &[char]) -> bool {
    let mut depth = 0i64;
    let mut index = 0;
    while index < text.len() {
        match text[index] {
            '\\' => index += 1,
            '{' => depth += 1,
            '}' => depth -= 1,
            '|' if depth == 0 => return true,
            _ => {}
        }
        index += 1;
    }
    false
}

/// A space after the rewrite when an ASCII letter follows (it would otherwise join `\rangle`).
fn boundary(source: &[char], index: usize) -> &'static str {
    if source.get(index).is_some_and(|c| c.is_ascii_alphabetic()) {
        " "
    } else {
        ""
    }
}

/// The source with every complete \braket rewritten.
pub(super) fn normalize(source: &[char]) -> String {
    let mut output = String::new();
    let mut cursor = 0;
    while cursor < source.len() {
        let Some(found) = find_braket(source, cursor) else {
            output.extend(&source[cursor..]);
            break;
        };
        output.extend(&source[cursor..found]);
        let after = found + BRAKET.len();
        let Some(first) = package_argument(source, after) else {
            output.extend(&BRAKET);
            cursor = after;
            continue;
        };

        let second_start = skip_space(source, first.end);
        if let Some(second) = group_skipping_escapes(source, second_start) {
            let bra = normalize(&source[first.content.clone()]);
            let ket = normalize(&source[second.content]);
            output.push_str(&format!(
                r"\left\langle {bra}\middle\vert {ket}\right\rangle{}",
                boundary(source, second.end)
            ));
            cursor = second.end;
            continue;
        }

        let text = &source[first.content.clone()];
        let content = normalize(text);
        if has_top_level_bar(text) {
            output.push_str(&format!(r"\mathinner{{\langle{{{content}}}\rangle}}"));
        } else {
            output.push_str(&format!(
                r"\left\langle {content}\middle\vert {content}\right\rangle{}",
                boundary(source, first.end)
            ));
        }
        cursor = first.end;
    }
    output
}
