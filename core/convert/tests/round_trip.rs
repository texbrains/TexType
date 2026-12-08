//! Every math symbol of the command table through a Word equation and back: LaTeX -> MathML (typeset) -> OMML ->
//! MathML -> LaTeX (convert), the LaTeX read back laid out as the same MathML (the same drawing).

use convert::omml;
use typeset::commands::{all, symbol_named, Mode, What};
use typeset::mathml::latex_to_mathml;
use typeset::render::EngineSvgOptions;

/// Symbols a Word equation cannot give back, each with the reason.
const WORD_SPELLINGS: &[(&str, &str, &str)] = &[
    (
        r"\bot",
        r"\perp",
        "Word's \\perp is ⊥, the character of \\bot",
    ),
    (r"\doubleprime", r"\prime\prime", "Word writes f'' as ″"),
    (
        r"\Arrowvert",
        r"\|",
        "‖ is read as the norm bar \\|, which is drawn ∥ here",
    ),
];

fn mathml(latex: &str) -> String {
    latex_to_mathml(latex, &EngineSvgOptions::default()).unwrap_or_else(|e| format!("ERROR {e}"))
}

/// The LaTeX a Word equation of `latex` reads back as.
fn through_word(latex: &str) -> Result<String, String> {
    let written = omml::mathml_to_omml(&mathml(latex))?;
    let read = omml::omml_to_mathml(&written, false)?;
    omml::word_equation_latex(&read)
}

/// The MathML inside its `math` element.
fn inner(mathml: &str) -> &str {
    let start = mathml.find('>').map_or(0, |i| i + 1);
    let end = mathml.rfind("</math>").unwrap_or(mathml.len());
    mathml[start..end].trim()
}

/// The characters of a MathML, without its markup and layout.
fn text(mathml: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in mathml.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag && !c.is_whitespace() => out.push(c),
            _ => {}
        }
    }
    out
}

fn reads_back(latex: &str, back: &str) -> bool {
    let (want, got) = (mathml(latex), mathml(back));
    // the same drawing; or a letter in a style command (\mathrm{α}), an ordinary group around an ordinary letter;
    // or two commands of one character, which is all Word keeps
    got == want
        || (inner(&want).starts_with("<mi")
            && inner(&got) == format!("<mrow data-mjx-texclass=\"ORD\">{}</mrow>", inner(&want)))
        || (symbol_named(back.trim()).is_some() && text(&got) == text(&want))
        || WORD_SPELLINGS
            .iter()
            .any(|&(from, to, _)| (from, to) == (latex, back.trim()))
}

#[test]
fn every_math_symbol_reads_back_from_a_word_equation() {
    let mut wrong = Vec::new();
    for c in all() {
        let What::Symbol(_) = c.what else { continue };
        if c.mode == Mode::Text {
            continue;
        }
        let latex = format!("\\{}", c.names[0]);
        // a symbol the MathML writer has no MathML for never reaches Word
        if latex_to_mathml(&latex, &EngineSvgOptions::default()).is_err() {
            continue;
        }
        match through_word(&latex) {
            Ok(back) if reads_back(&latex, &back) => {}
            Ok(back) => wrong.push(format!("{latex} -> {back}")),
            Err(e) => wrong.push(format!("{latex}: {e}")),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} symbols read back otherwise:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
