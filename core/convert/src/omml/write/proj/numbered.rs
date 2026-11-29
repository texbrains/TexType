//! TexType's numbered Word equation: Word's own numbered form (the formula, "#" and the number in brackets, in an
//! equation array), its number made of fields only, so that Word updates it without TexType:
//! - the chapter and section numbers are MathType's counters, set by the hidden chapter / section breaks
//!   (`SEQ MTChap \c`, `SEQ MTSec \c`), the same for Word equations and MathType objects;
//! - the equation number is Word's caption series for equations (the label: 公式, Equation, ...), so that Word's Insert
//!   Caption continues it and Insert Cross-reference lists it. The breaks restart it.

use super::converter::{numbered_host, NumberedBuilder};
use crate::omml::dotnet::dom::NodeId;

/// The number's parts: the series label, whether the chapter and the section come first, and the separator before
/// the equation number ("." or "-"; between chapter and section it is always ".").
pub fn build_numbered_equation(
    semantic_omml: &str,
    label: &str,
    chapter: bool,
    section: bool,
    separator: &str,
) -> Result<String, String> {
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
    if !matches!(separator, "." | "-") {
        return Err(format!("the number separator {separator:?} is not . or -"));
    }
    if section && !chapter {
        return Err("a section number needs the chapter number before it".into());
    }
    let series = if label.chars().any(char::is_whitespace) {
        format!("\"{label}\"")
    } else {
        label.to_string()
    };
    numbered_host(semantic_omml, |builder| {
        let mut nodes = Vec::new();
        if chapter {
            nodes.extend(builder.native_field(" SEQ MTChap \\c \\* Arabic \\* MERGEFORMAT ", "1"));
            if section {
                nodes.push(literal(builder, "."));
                nodes.extend(
                    builder.native_field(" SEQ MTSec \\c \\* Arabic \\* MERGEFORMAT ", "1"),
                );
            }
            nodes.push(literal(builder, separator));
        }
        let instruction = format!(" SEQ {series} \\* ARABIC \\* MERGEFORMAT ");
        nodes.extend(builder.native_field(&instruction, "1"));
        Ok(nodes)
    })
}

// A separator is literal text (m:nor), not a mathematical operator.
fn literal(builder: &mut NumberedBuilder, text: &str) -> NodeId {
    let run = builder.text_run(text);
    let normal = builder.math_element("nor");
    let properties = builder.math_element("rPr");
    builder.doc.append(properties, normal);
    builder.doc.add_first(run, properties);
    run
}
