//! Behaviour the Windows corpus does not reach (it has no extended integrals
//! and no document-level whitespace), derived from WordOmmlFromMathMl.cs.

use super::converter;
use crate::omml::write::prep;
use crate::omml::write::proj as port;
use port::{Counter, CounterStyle, NumberPart};

const MML: &str = "http://www.w3.org/1998/Math/MathML";

#[test]
fn extended_integrals_are_restored_after_the_projection() {
    let s11 = format!(
        "<math xmlns=\"{MML}\" display=\"block\"><msub><mo>\u{2230}</mo><mi>V</mi></msub><mrow><mi>f</mi></mrow></math>"
    );
    let (prepared, nary) = prep::replace_extended_integrals_with_office_placeholders(&s11).unwrap();
    assert_eq!(nary, vec!["\u{2230}".to_string()]);
    assert_eq!(prepared, s11.replace('\u{2230}', "\u{222B}"));
    let projection = port::project(&prepared).unwrap();
    assert!(projection.contains("<m:chr m:val=\"\u{222B}\" />"));
    let restored = converter::restore_extended_integral_characters(
        &port::extract_single_omath(&projection).unwrap(),
        &nary,
    )
    .unwrap();
    assert_eq!(
        restored,
        projection.replace(
            "<m:chr m:val=\"\u{222B}\" />",
            "<m:chr m:val=\"\u{2230}\" />"
        )
    );
    let omml = port::finish_omml(
        &projection,
        &prepared,
        &nary,
        prep::is_block_mathml(&prepared),
    )
    .unwrap();
    assert!(omml.contains("<m:chr m:val=\"\u{2230}\" />"));
    // A changed n-ary count is an error, as in the C#.
    let error = converter::restore_extended_integral_characters(
        &projection,
        &[nary[0].clone(), nary[0].clone()],
    );
    assert!(error
        .unwrap_err()
        .starts_with("InvalidDataException: Office changed the number of n-ary operators"));
}

#[test]
fn document_whitespace_is_kept_by_the_placeholder_pass() {
    let s11 = format!("\n<math xmlns=\"{MML}\"><mo>\u{222B}</mo></math>\r\n");
    let (prepared, nary) = prep::replace_extended_integrals_with_office_placeholders(&s11).unwrap();
    assert_eq!(
        prepared,
        format!("\r\n<math xmlns=\"{MML}\"><mo>\u{222B}</mo></math>\r\n")
    );
    assert_eq!(nary, vec!["\u{222B}".to_string()]);
    assert!(!prep::is_block_mathml(&prepared));
}

#[test]
fn numbered_host_carries_the_run_fonts() {
    let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let m = "http://schemas.openxmlformats.org/officeDocument/2006/math";
    let omml = format!(
        "<m:oMath xmlns:m=\"{m}\" xmlns:w=\"{w}\"><m:r><w:rPr><w:rFonts w:ascii=\"Cambria Math\" /><w:sz w:val=\"24\" /></w:rPr><m:t>x</m:t></m:r></m:oMath>"
    );
    let number = |label, parts| port::EquationNumber { label, parts };
    let one = NumberPart::Counter(Counter::Equation, CounterStyle::Arabic);
    let numbered = port::build_numbered_equation(&omml, &number("Equation", vec![one])).unwrap();
    assert!(numbered.contains(&format!(
        "<eqArrPr><maxDist p4:val=\"1\" xmlns:p4=\"{m}\" /><ctrlPr><rPr xmlns=\"{w}\">\
         <rFonts p6:ascii=\"Cambria Math\" xmlns:p6=\"{w}\" /><sz p6:val=\"24\" xmlns:p6=\"{w}\" /><i /></rPr></ctrlPr></eqArrPr>"
    )), "{numbered}");
    assert!(port::build_numbered_equation(&omml, &number("Eq\\1", vec![one])).is_err());
    assert!(port::build_numbered_equation(&omml, &number("Eq", vec![])).is_err());
    assert!(port::build_numbered_equation(&omml, &number("Eq", vec![one, one])).is_err());
}
