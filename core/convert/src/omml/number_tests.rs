//! The numbers of Word equations, written and taken off again, in the formats MathType's own numbers were measured in
//! (testing/corpus/mathtype/numbers.jsonl).

use super::{Counter, CounterStyle, EquationNumber, NumberPart};
use regex::Regex;

const FONT: &str = "Latin Modern Math";

/// E=mc^2 as it goes into a document with that math font.
fn formula() -> String {
    let omml = super::mathml_to_omml(
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\"><mi>E</mi><mo>=</mo><mi>m</mi><msup><mi>c</mi><mn>2</mn></msup></math>",
    )
    .expect("converts");
    super::insertion_omml(&omml, FONT).expect("names the font")
}

/// A number in a format in MathType's notation, its parts as the add-in reads them (hosts/windows/Shared,
/// NumberPattern.cs).
fn number(format: &str) -> EquationNumber<'_> {
    let mut parts = Vec::new();
    let mut rest = format;
    while let Some(at) = rest.find('#') {
        if at > 0 {
            parts.push(NumberPart::Text(&rest[..at]));
        }
        let mut token = rest[at + 1..].chars();
        let counter = match token.next() {
            Some('C') => Counter::Chapter,
            Some('S') => Counter::Section,
            Some('E') => Counter::Equation,
            other => panic!("{format}: #{other:?}"),
        };
        let style = match token.next() {
            Some('1') => CounterStyle::Arabic,
            Some('I') => CounterStyle::UpperRoman,
            Some('i') => CounterStyle::LowerRoman,
            Some('A') => CounterStyle::UpperLetter,
            Some('a') => CounterStyle::LowerLetter,
            other => panic!("{format}: style {other:?}"),
        };
        parts.push(NumberPart::Counter(counter, style));
        rest = token.as_str();
    }
    if !rest.is_empty() {
        parts.push(NumberPart::Text(rest));
    }
    EquationNumber {
        label: "公式",
        parts,
    }
}

fn numbered(format: &str) -> String {
    super::numbered_equation(&formula(), &number(format)).expect(format)
}

fn latex(omml: &str) -> String {
    let mathml = super::omml_to_mathml(omml, true).expect("reads");
    super::word_equation_latex(&mathml).expect("latex")
}

/// The number as it reads from its "#" on: the fields' codes left out, Word's delimiter in ⟨ ⟩ with its brackets.
fn shown(omml: &str) -> String {
    let regex = |pattern: &str| Regex::new(pattern).expect("a pattern");
    let number = &omml[omml.find(">#<").expect("a number") + 1..];
    let bracket = |name: &str, default: &str| {
        regex(&format!("<{name} \\w+:val=\"([^\"]+)\""))
            .captures(number)
            .map_or(default.to_owned(), |found| found[1].to_owned())
    };
    let number = regex("<instrText[^>]*>[^<]*").replace_all(number, "");
    let number = number
        .replace("<d>", &format!("⟨{}", bracket("begChr", "(")))
        .replace("</d>", &format!("{}⟩", bracket("endChr", ")")));
    let text = regex("<[^>]*>").replace_all(&number, "");
    text.replace("&lt;", "<").replace("&gt;", ">")
}

#[test]
fn a_number_in_any_measured_format_is_no_part_of_the_formula() {
    let rows: Vec<serde_json::Value> =
        include_str!("../../../../testing/corpus/mathtype/numbers.jsonl")
            .lines()
            .map(|line| serde_json::from_str(line).expect("a row"))
            .collect();
    assert_eq!(rows.len(), 30);
    for row in &rows {
        let format = row["format"].as_str().expect("format");
        let numbered = numbered(format);
        assert_eq!(latex(&numbered), "E=mc^2", "{format}: {numbered}");
        // the first of MathType's numbers: every counter at 1
        let one = row["shown"][0].as_str().expect("shown");
        assert_eq!(
            shown(&numbered).replace(['⟨', '⟩'], ""),
            format!("#{one}"),
            "{format}"
        );

        // numbered again from its own OMML: the number changes, the formula stays; and without a number
        let again = super::renumbered(&numbered, Some(&number("[#C1-#E1]")), FONT).expect(format);
        assert_eq!(shown(&again), "#⟨[1-1]⟩", "{format}");
        assert_eq!(latex(&again), "E=mc^2", "{format}");
        let plain = super::renumbered(&numbered, None, FONT).expect(format);
        assert!(
            !plain.contains("SEQ") && !plain.contains("eqArr") && !plain.contains('#'),
            "{format}: {plain}"
        );
        assert_eq!(latex(&plain), "E=mc^2", "{format}");
    }
}

#[test]
fn only_plain_brackets_are_words_delimiter() {
    for (format, expected) in [
        ("(#C1.#E1)", "#⟨(1.1)⟩"),
        ("{#E1}", "#⟨{1}⟩"),
        ("式(#C1-#E1)a", "#式⟨(1-1)⟩a"),
        ("[附#CA.#E1]", "#⟨[附A.1]⟩"),
        ("（#C1-#E1）", "#（1-1）"),
        ("【#E1】", "#【1】"),
        ("#CI.#SA-#Ea", "#I.A-a"),
        // brackets that do not enclose the number
        ("(a) #E1", "#(a) 1"),
        ("(#E1]", "#(1]"),
        ("((#E1))", "#(⟨(1)⟩)"),
    ] {
        assert_eq!(shown(&numbered(format)), expected, "{format}");
    }
}

#[test]
fn the_counters_are_the_breaks_and_the_caption_series() {
    let omml = numbered("(#CA.#Si-#E1)");
    let codes: Vec<&str> = Regex::new("<instrText[^>]*>([^<]*)")
        .unwrap()
        .captures_iter(&omml)
        .map(|found| found.get(1).expect("code").as_str())
        .collect();
    assert_eq!(
        codes,
        [
            " SEQ MTChap \\c \\* Alphabetic \\* MERGEFORMAT ",
            " SEQ MTSec \\c \\* roman \\* MERGEFORMAT ",
            " SEQ 公式 \\* ARABIC \\* MERGEFORMAT ",
        ]
    );
    // every run names the document's math font, the text and the letters too
    assert!(
        !omml[omml.find(">#<").expect("a number")..].contains("Cambria Math"),
        "{omml}"
    );
    assert!(super::numbered_equation(&formula(), &number("(#C1)")).is_err());
    assert!(super::numbered_equation(&formula(), &number("(#E1.#E1)")).is_err());
}

/// Word joins runs of the same look: the formula's end, the "#" and the number's text can be one run.
#[test]
fn a_number_in_the_formulas_last_run_is_taken_off() {
    let number = |text: &str| {
        format!(
            "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><m:eqArr><m:e><m:r><m:t>{text}</m:t></m:r><m:r><w:fldChar w:fldCharType=\"begin\"/></m:r><m:r><m:t> SEQ Equation \\* ARABIC </m:t></m:r><m:r><w:fldChar w:fldCharType=\"separate\"/></m:r><m:r><m:t>1</m:t></m:r><m:r><w:fldChar w:fldCharType=\"end\"/></m:r></m:e></m:eqArr></m:oMath>"
        )
    };
    assert_eq!(latex(&number("a+b#")), "a+b");
    assert_eq!(latex(&number("a+b#No. ")), "a+b");
    assert_eq!(latex(&number("a#b#")), "a\\#b");
}
