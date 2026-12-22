//! TexType's numbered Word equation: Word's own numbered form (the formula, "#" and the number, in an equation array),
//! its counters made of fields, so that Word updates the number without TexType:
//! - the chapter and section numbers are MathType's counters, set by the hidden chapter / section breaks
//!   (`SEQ MTChap \c`, `SEQ MTSec \c`), the same for Word equations and MathType objects;
//! - the equation number is Word's caption series for equations (the label: 公式, Equation, ...), so that Word's Insert
//!   Caption continues it and Insert Cross-reference lists it. The breaks restart it.
//!
//! What stands around the counters is as Word makes it of a typed number: round, square and curly brackets around the
//! whole number are Word's delimiter, every other text is normal text (m:nor). As delimiters, Word 16 and WPS 12.1 draw
//! full-width brackets narrow or as empty boxes; as text they are what the user typed (measured 2026-12-21). A letter or
//! a roman number is normal text too: WPS saves an unmarked one as a mathematical letter (U+1D434; measured).

use super::converter::{numbered_host, NumberedBuilder};
use crate::omml::dotnet::dom::NodeId;

/// A Word equation's number: the series it counts in (Word's caption label for equations) and its parts, in order.
#[derive(Clone, Debug)]
pub struct EquationNumber<'a> {
    pub label: &'a str,
    pub parts: Vec<NumberPart<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberPart<'a> {
    Text(&'a str),
    Counter(Counter, CounterStyle),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counter {
    Chapter,
    Section,
    Equation,
}

/// 1, I, i, A or a.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterStyle {
    Arabic,
    UpperRoman,
    LowerRoman,
    UpperLetter,
    LowerLetter,
}

/// The equation with its number, in the font and size of its mathematical runs.
pub fn build_numbered_equation(
    semantic_omml: &str,
    number: &EquationNumber,
) -> Result<String, String> {
    let label = number.label;
    let valid_label = !label.trim().is_empty()
        && label.chars().count() <= 40
        && !label
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\\' | '{' | '}'));
    if !valid_label {
        return Err(format!(
            "the equation series name {label:?} cannot name a Word field"
        ));
    }
    // each field of the series counts one on
    let counts = |part: &&NumberPart| matches!(part, NumberPart::Counter(Counter::Equation, _));
    if number.parts.iter().filter(counts).count() != 1 {
        return Err("a number holds the equation counter once".into());
    }
    let series = if label.chars().any(char::is_whitespace) {
        format!("\"{label}\"")
    } else {
        label.to_string()
    };
    numbered_host(semantic_omml, |builder| {
        number_nodes(builder, &series, &number.parts)
    })
}

fn number_nodes(builder: &mut NumberedBuilder, series: &str, parts: &[NumberPart]) -> Vec<NodeId> {
    let is_counter = |part: &NumberPart| matches!(part, NumberPart::Counter(..));
    let first = parts.iter().position(is_counter).expect("a counter");
    let last = parts.iter().rposition(is_counter).expect("a counter");
    let (opening, closing) = (text_of(&parts[..first]), text_of(&parts[last + 1..]));
    let counters = &parts[first..=last];
    let Some((open, close)) = delimiter(&opening, &closing) else {
        return with_text(builder, series, &opening, counters, &closing);
    };
    let (before, inside) = (&opening[..open], &opening[open + 1..]);
    let inside = with_text(builder, series, inside, counters, &closing[..close]);
    let mut nodes = builder.normal_text(before);
    nodes.push(builder.delimiter(&opening[open..=open], &closing[close..=close], inside));
    nodes.extend(builder.normal_text(&closing[close + 1..]));
    nodes
}

fn text_of(parts: &[NumberPart]) -> String {
    let text = |part: &NumberPart| match *part {
        NumberPart::Text(text) => text.to_owned(),
        NumberPart::Counter(..) => String::new(),
    };
    parts.iter().map(text).collect()
}

/// Where the brackets of Word's delimiter are, in the text before the counters and in the text after them: a round,
/// square or curly pair around the whole number, no other such bracket between them.
fn delimiter(opening: &str, closing: &str) -> Option<(usize, usize)> {
    const BRACKETS: [char; 6] = ['(', ')', '[', ']', '{', '}'];
    let (open, close) = (opening.rfind(BRACKETS)?, closing.find(BRACKETS)?);
    let pair = (&opening[open..=open], &closing[close..=close]);
    matches!(pair, ("(", ")") | ("[", "]") | ("{", "}")).then_some((open, close))
}

/// The counters and what is between them, with text before and after.
fn with_text(
    builder: &mut NumberedBuilder,
    series: &str,
    before: &str,
    counters: &[NumberPart],
    after: &str,
) -> Vec<NodeId> {
    let mut nodes = builder.normal_text(before);
    for part in counters {
        nodes.extend(match *part {
            NumberPart::Text(text) => builder.normal_text(text),
            NumberPart::Counter(counter, style) => counter_field(builder, series, counter, style),
        });
    }
    nodes.extend(builder.normal_text(after));
    nodes
}

fn counter_field(
    builder: &mut NumberedBuilder,
    series: &str,
    counter: Counter,
    style: CounterStyle,
) -> Vec<NodeId> {
    // Word's name for the style, as MathType writes it (its first letter says capitals or not), and 1 in that style
    let (name, one) = match style {
        CounterStyle::Arabic => ("Arabic", "1"),
        CounterStyle::UpperRoman => ("Roman", "I"),
        CounterStyle::LowerRoman => ("roman", "i"),
        CounterStyle::UpperLetter => ("Alphabetic", "A"),
        CounterStyle::LowerLetter => ("alphabetic", "a"),
    };
    let code = match counter {
        Counter::Chapter => format!(" SEQ MTChap \\c \\* {name} \\* MERGEFORMAT "),
        Counter::Section => format!(" SEQ MTSec \\c \\* {name} \\* MERGEFORMAT "),
        // Word's captions write the capital styles all in capitals
        Counter::Equation if name.starts_with(char::is_uppercase) => {
            let name = name.to_uppercase();
            format!(" SEQ {series} \\* {name} \\* MERGEFORMAT ")
        }
        Counter::Equation => format!(" SEQ {series} \\* {name} \\* MERGEFORMAT "),
    };
    builder.native_field(&code, one, style != CounterStyle::Arabic)
}
