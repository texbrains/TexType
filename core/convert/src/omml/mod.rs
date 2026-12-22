//! Word equations (OMML), in both directions:
//! - `write`: MathML -> OMML, the numbered equation host (Word's own # and SEQ field) and the document's math font
//!   on every run;
//! - `read`: OMML -> MathML -> LaTeX, written the way people type it;
//! - `presentation`: an equation in PowerPoint's form (DrawingML run properties).
//!
//! Both are byte-exact ports of a C# converter running on .NET 8, so they reproduce .NET's XML tree, strings and
//! Unicode data (`dotnet`). testing/corpus/omml holds that converter's output; the ports must reproduce it exactly
//! (core/convert/tests/omml.rs). Errors are the C# exceptions as text ("InvalidDataException: ...").

mod dotnet;
mod presentation;
mod read;
mod write;

pub use presentation::presentation_omml;
pub use write::proj::{Counter, CounterStyle, EquationNumber, NumberPart};

/// The equation in Word's own numbered form with TexType's number (`write::proj::numbered`), which has the font the
/// equation's runs name.
pub fn numbered_equation(omml: &str, number: &EquationNumber) -> Result<String, String> {
    write::proj::build_numbered_equation(omml, number)
}

/// An exported Word equation numbered again from its own OMML (never through LaTeX, so nothing else of it changes):
/// its number, if it has one, taken off, then `number` put on (none: it stays unnumbered); every run names
/// `math_font`.
pub fn renumbered(
    word_open_xml: &str,
    number: Option<&EquationNumber>,
    math_font: &str,
) -> Result<String, String> {
    let (doc, equation) = read::without_number(word_open_xml)?;
    let omml = insertion_omml(&write::proj::element_to_string(&doc, equation)?, math_font)?;
    match number {
        Some(number) => numbered_equation(&omml, number),
        None => Ok(omml),
    }
}

/// One m:oMath for Presentation MathML (as MathJax writes it for our LaTeX).
pub fn mathml_to_omml(mathml: &str) -> Result<String, String> {
    let prepared = write::prep::prepare_mathml_for_omml(mathml)?;
    let projection = write::proj::project(&prepared.mathml)?;
    write::proj::finish_omml(
        &projection,
        &prepared.mathml,
        &prepared.nary_characters,
        prepared.is_block,
    )
}

/// What goes into the document: the equation's single m:oMath, with the document's math font named on every
/// mathematical run and control property (normal text keeps the text font).
pub fn insertion_omml(omml: &str, math_font_name: &str) -> Result<String, String> {
    write::proj::apply_explicit_transfer_math_font(
        &write::proj::extract_single_omath(omml)?,
        math_font_name,
    )
}

/// The one m:oMath of Word's export of an equation, with the namespaces it uses.
pub fn extract_single_omath(xml: &str) -> Result<String, String> {
    write::proj::extract_single_omath(xml)
}

/// The math font an equation names (Cambria Math when none is given).
pub fn normalize_math_font_name(math_font_name: &str) -> String {
    write::proj::normalize_math_font_name(math_font_name)
}

/// One Word equation (an m:oMath or m:oMathPara element) as MathML, display="block" or "inline".
pub fn omml_to_mathml(omml: &str, display: bool) -> Result<String, String> {
    read::omml_to_mathml(omml, display)
}

/// MathML as LaTeX, the converter's literal form (`x^{2}`).
pub fn mathml_to_latex(mathml: &str) -> Result<String, String> {
    read::mathml_to_latex(mathml)
}

/// MathML read back from a Word equation as LaTeX written the way people type it (`x^2`). Word equations store no
/// TexType source, so this is all the user gets back.
pub fn word_equation_latex(mathml: &str) -> Result<String, String> {
    read::mathml_to_word_equation_latex(mathml)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    /// Where two texts part, with 40 characters before and 80 after, counted in characters.
    fn first_difference(expected: &str, actual: &str) -> String {
        let (expected, actual): (Vec<char>, Vec<char>) =
            (expected.chars().collect(), actual.chars().collect());
        let position = expected
            .iter()
            .zip(&actual)
            .position(|(e, a)| e != a)
            .unwrap_or(expected.len().min(actual.len()));
        let from = position.saturating_sub(40);
        let window = |text: &[char]| -> String {
            text[from.min(text.len())..text.len().min(position + 80)]
                .iter()
                .collect()
        };
        format!(
            "at character {position}: expected …{}… got …{}…",
            window(&expected),
            window(&actual)
        )
    }

    fn compare(
        failures: &mut Vec<String>,
        what: String,
        expected: &str,
        actual: Result<String, String>,
    ) {
        match actual {
            Ok(actual) if actual == expected => {}
            Ok(actual) => failures.push(format!("{what}: {}", first_difference(expected, &actual))),
            Err(error) => failures.push(format!("{what}: {error}")),
        }
    }

    /// MathML -> OMML for every row and what goes into the document. (The corpus's numbered columns are the reference
    /// converter's heading-style numbers, which TexType replaced by the chapter breaks' numbers: `numbered`.)
    fn check_rows(rows: &[serde_json::Value]) -> (usize, Vec<String>) {
        let mut failures = Vec::new();
        let mut checked = 0;
        for row in rows {
            let source = row["source"].as_str().unwrap_or("?");
            let (Some(mathml), Some(omml)) = (row["mathml"].as_str(), row["omml"].as_str()) else {
                continue;
            };
            checked += 1;
            compare(
                &mut failures,
                format!("{source}: OMML"),
                omml,
                super::mathml_to_omml(mathml),
            );
            if let Some(expected) = row["insertion"].as_str() {
                let actual = super::insertion_omml(omml, "Cambria Math");
                compare(
                    &mut failures,
                    format!("{source} insertion"),
                    expected,
                    actual,
                );
            }
        }
        (checked, failures)
    }

    #[test]
    fn reproduces_the_reference_converter() {
        let rows: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../../testing/corpus/omml/mathml-to-omml.json"
        ))
        .expect("the corpus is JSON");
        let (checked, failures) = check_rows(&rows);
        assert!(checked > 100, "only {checked} reference rows");
        assert!(
            failures.is_empty(),
            "{} of {checked} differ:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// The whole reference corpus of the C# converter (3,176 formulas, kept outside the repository):
    /// `OMML_WRITE_CORPUS=<forward.json> cargo test -p convert -- --ignored full_reference_corpus`.
    #[test]
    #[ignore]
    fn reproduces_the_full_reference_corpus() {
        let path = std::env::var("OMML_WRITE_CORPUS").expect("set OMML_WRITE_CORPUS");
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(path).expect("the corpus is readable"))
                .expect("the corpus is JSON");
        let (checked, failures) = check_rows(&rows);
        let mut report = String::new();
        for failure in failures.iter().take(20) {
            let _ = writeln!(report, "{failure}");
        }
        assert!(
            failures.is_empty(),
            "{} of {checked} differ:\n{report}",
            failures.len()
        );
    }
}

#[cfg(test)]
mod number_tests;
