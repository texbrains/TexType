//! The compatibility macros expanded (expandCompatibilityMacros in kernel-macros.ts): each macro's arguments
//! expanded, put into its definition, and the result expanded again, at most 16 levels deep. Comments are copied.

use std::collections::HashSet;

use super::scan::{control_word_end, is_escaped, macro_argument};
use super::table::lookup;

const MAX_DEPTH: usize = 16;

/// The definition with `#1`..`#9` replaced by the arguments (a number without an argument stays as written).
fn substitute(definition: &str, arguments: &[String]) -> String {
    let mut output = String::new();
    let mut chars = definition.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '#' {
            if let Some(&digit @ '1'..='9') = chars.peek() {
                chars.next();
                match arguments.get(digit as usize - '1' as usize) {
                    Some(argument) => output.push_str(argument),
                    None => {
                        output.push('#');
                        output.push(digit);
                    }
                }
                continue;
            }
        }
        output.push(c);
    }
    output
}

/// The macro at `index` (a backslash starting the control word that ends at `name_end`) expanded, with the position
/// after its arguments; none when it is no macro here or its arguments are incomplete.
fn expand_macro(
    source: &[char],
    index: usize,
    name_end: usize,
    keep: &HashSet<String>,
    depth: usize,
) -> Option<(String, usize)> {
    let name: String = source[index + 1..name_end].iter().collect();
    if keep.contains(&name) {
        return None;
    }
    let (definition, count) = lookup(&name)?;
    let mut cursor = name_end;
    let mut arguments = Vec::with_capacity(count);
    for _ in 0..count {
        let argument = macro_argument(source, cursor)?;
        arguments.push(expand(&source[argument.content], keep, depth + 1));
        cursor = argument.end;
    }
    let replacement: Vec<char> = substitute(definition, &arguments).chars().collect();
    Some((expand(&replacement, keep, depth + 1), cursor))
}

/// The source with the compatibility macros not in `keep` expanded.
pub(super) fn expand(source: &[char], keep: &HashSet<String>, depth: usize) -> String {
    if depth >= MAX_DEPTH || !source.contains(&'\\') {
        return source.iter().collect();
    }
    let mut output = String::new();
    let mut index = 0;
    while index < source.len() {
        let c = source[index];
        if c == '%' && !is_escaped(source, index) {
            match source[index..].iter().position(|&c| c == '\n') {
                None => {
                    output.extend(&source[index..]);
                    return output;
                }
                Some(offset) => {
                    output.extend(&source[index..=index + offset]);
                    index += offset + 1;
                    continue;
                }
            }
        }
        if c != '\\' || is_escaped(source, index) {
            output.push(c);
            index += 1;
            continue;
        }
        let Some(name_end) = control_word_end(source, index) else {
            output.push(c);
            index += 1;
            continue;
        };
        match expand_macro(source, index, name_end, keep, depth) {
            Some((expanded, end)) => {
                output.push_str(&expanded);
                index = end;
            }
            None => {
                output.extend(&source[index..name_end]);
                index = name_end;
            }
        }
    }
    output
}
