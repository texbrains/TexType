//! braket.sty's `\\Braket`, `\\Set`, `\\set` for the package scanner (kernel_packages.rs): braket.sty makes `|` active
//! in their argument, so the argument is split at its bars, each part a slot.
//! Ported from ui/kernel/src/kernel/latex-commands/kernel-packages.ts.

use super::kernel_xparse::{Cursor, XArgs};
use crate::commands::kinds::{Bars, Reading};

/// Whether braket.sty's argument has a | of its own (not inside braces).
pub(super) fn has_top_level_bar(text: &str) -> bool {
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

/// A braket.sty reading at the cursor: its expansion, or None when the input is not its form (or the reading is not
/// one of braket.sty's).
pub fn read(reading: &Reading, c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    match *reading {
        Reading::Bars(Bars::Braket) => big_braket(c, a),
        Reading::Bars(Bars::BigSet) => big_set(c, a),
        Reading::Bars(Bars::SmallSet) => small_set(c, a),
        _ => None,
    }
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
}
