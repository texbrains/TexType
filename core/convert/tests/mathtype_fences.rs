//! A pair of expanding brackets as a MathType template, chosen by both brackets (MathType draws a template's own
//! brackets whatever characters it carries: the left bracket alone made |x> a |x|, the owner's ket, 2026-12-09).

use convert::mathtype::mtef::{Mtef, Record, Template};
use convert::mathtype::read;
use typeset::mathml::latex_to_mathml;
use typeset::render::EngineSvgOptions;

// MathType's template selectors
const BRACE: u8 = 2;
const BAR: u8 = 4;
const INTERVAL: u8 = 9;
const DIRAC: u8 = 30;

fn written(latex: &str) -> Mtef {
    let mathml = latex_to_mathml(latex, &EngineSvgOptions::default()).expect("MathML");
    convert::mathtype::write::from_mathml(&mathml, true).expect("written")
}

fn first_template(records: &[Record]) -> Option<&Template> {
    records.iter().find_map(|record| match record {
        Record::Template(t) => Some(t),
        Record::Line(line) => first_template(&line.content),
        _ => None,
    })
}

/// A template's lines (true: null) and its own characters, in order.
fn parts(t: &Template) -> (Vec<bool>, Vec<u16>) {
    let lines = t
        .content
        .iter()
        .filter_map(|r| match r {
            Record::Line(line) => Some(line.content.is_empty()),
            _ => None,
        })
        .collect();
    let chars = t
        .content
        .iter()
        .filter_map(|r| match r {
            Record::Char(c) => c.mt_code,
            _ => None,
        })
        .collect();
    (lines, chars)
}

fn read_back(model: &Mtef) -> String {
    convert::omml::word_equation_latex(&read::to_mathml(model)).expect("LaTeX")
}

#[test]
fn a_bra_and_a_ket_are_mathtype_s_dirac_template() {
    // as MathType writes them (testing/corpus/mathtype/read.jsonl genuine/fences): both slots, the unused one null,
    // the bar always its left bar code
    let ket = written(r"\left|\xi\right\rangle");
    let t = first_template(&ket.records).expect("a template");
    assert_eq!((t.selector, t.variation), (DIRAC, 0x02));
    assert_eq!(parts(t), (vec![true, false], vec![0xEC07, 0x232A]));
    let latex = read_back(&ket);
    assert!(
        latex.contains(r"\left|") && latex.contains(r"\right\rangle"),
        "{latex}"
    );

    let bra = written(r"\left\langle\xi\right|");
    let t = first_template(&bra.records).expect("a template");
    assert_eq!((t.selector, t.variation), (DIRAC, 0x01));
    assert_eq!(parts(t), (vec![false, true], vec![0x2329, 0xEC07]));
    let latex = read_back(&bra);
    assert!(
        latex.contains(r"\left\langle") && latex.contains(r"\right|"),
        "{latex}"
    );
}

#[test]
fn two_brackets_without_a_template_nest_and_read_back_as_one_pair() {
    // the closing bracket's template (right side only) around the opening one's (left side only)
    let mixed = written(r"\left\{x\right|");
    let outer = first_template(&mixed.records).expect("a template");
    assert_eq!((outer.selector, outer.variation), (BAR, 0x02));
    assert_eq!(parts(outer).1, vec![0xEC08]);
    let inner = first_template(&outer.content).expect("the opening bracket's template");
    assert_eq!((inner.selector, inner.variation), (BRACE, 0x01));
    let latex = read_back(&mixed);
    assert!(
        latex.contains(r"\left\{") && latex.contains(r"\right|") && !latex.contains(r"\left."),
        "{latex}"
    );
}

#[test]
fn a_pair_of_one_kind_and_an_interval_keep_their_templates() {
    let bars = written(r"\left|x\right|");
    let t = first_template(&bars.records).expect("a template");
    assert_eq!((t.selector, t.variation), (BAR, 0x03));
    let interval = written(r"\left(x\right]");
    let t = first_template(&interval.records).expect("a template");
    assert_eq!(t.selector, INTERVAL);
}
