//! Commands going in as the toolbar, the candidates and the shortcuts insert them: a template wraps the selection, an
//! accent takes the expression before the caret, Ctrl+G and a letter type a Greek letter; each is one undo step.

use editing::editor::{Editor, Key, Modifiers};
use typeset::commands::catalogue;
use typeset::render::EngineSvgOptions;

fn row(id: &str) -> typeset::commands::CatalogueRow {
    catalogue()
        .into_iter()
        .find(|r| r.id == id)
        .expect("a catalogue row")
}

fn editor(latex: &str) -> Editor {
    Editor::from_latex(latex, EngineSvgOptions::default()).expect("a formula")
}

#[test]
fn a_template_wraps_the_selection_and_an_accent_takes_what_precedes_the_caret() {
    let mut e = editor("a+b");
    e.model.set_selection(2, 3);
    assert!(e.insert_command(&row("frac")));
    assert_eq!(e.model.latex(), "a+\\frac{b}{\\placeholder{}}");
    let mut e = editor("x");
    assert!(e.insert_command(&row("hat")));
    assert_eq!(e.model.latex(), "\\hat{x}");
    e.key(
        Key::Char('z'),
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(e.model.latex(), "x");
}

// The formula after `id` goes in with all of `latex` selected.
fn wrapped(latex: &str, id: &str) -> String {
    let mut e = editor(latex);
    let end = e.model.last_offset();
    e.model.set_selection(0, end);
    assert!(e.insert_command(&row(id)), "{id} goes in");
    e.model.latex()
}

#[test]
fn a_selection_goes_into_the_template_s_main_slot_and_the_template_stays_whole() {
    // the summand: the series keeps its =0 and its infinity, the finite sum its index
    assert_eq!(
        wrapped("a", "series"),
        "\\sum_{\\placeholder{}=0}^{\\infty}a"
    );
    assert_eq!(
        wrapped("a", "sum-finite"),
        "\\sum_{\\placeholder{}=\\placeholder{}}^{\\placeholder{}}a"
    );
    // the integrand: the line integral keeps its empty lower limit
    assert_eq!(
        wrapped("a", "lineintegral"),
        "\\int_{\\placeholder{}}a\\,\\mathrm{d}s"
    );
    // the radicand, the base under its annotation
    assert_eq!(wrapped("a", "nthroot"), "\\sqrt[\\placeholder{}]{a}");
    assert_eq!(wrapped("a", "overset"), "\\overset{\\placeholder{}}{a}");
    // no body slot: the first (the numerator); scripts alone: the selection is their base
    assert_eq!(wrapped("a", "frac"), "\\frac{a}{\\placeholder{}}");
    assert_eq!(wrapped("A", "transpose"), "A^{\\mathsf{T}}");
    // a slot right after a command name: a letter does not lengthen the name
    assert_eq!(
        wrapped("q", "anglebrackets"),
        "\\left\\langle q\\right\\rangle"
    );
}

#[test]
fn every_template_keeps_the_selection_it_wraps() {
    for row in catalogue() {
        if !(row.template.contains("\\placeholder{}") || row.template.starts_with(['^', '_'])) {
            continue;
        }
        let mut e = editor("q");
        e.model.set_selection(0, e.model.last_offset());
        if e.insert_command(&row) {
            assert!(
                e.model.latex().contains('q'),
                "{} lost the selection: {}",
                row.id,
                e.model.latex()
            );
        }
    }
}

#[test]
fn an_operator_relation_or_arrow_before_the_caret_is_no_expression_to_take() {
    // by its class in the command table: \subset, \ll, \mapsto, \oplus as \le and \times are
    for before in ["\\subset", "\\ll", "\\mapsto", "\\oplus", "\\le", "\\times"] {
        let mut e = editor(&format!("a{before}"));
        let end = e.model.last_offset();
        e.model.set_selection(end, end);
        assert!(e.insert_command(&row("hat")));
        assert_eq!(
            e.model.latex(),
            format!("a{before}\\hat{{}}"),
            "after {before}"
        );
    }
}

#[test]
fn ctrl_g_and_a_letter_type_a_greek_letter() {
    let mut e = editor("");
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    e.key(Key::Char('g'), ctrl);
    e.key(Key::Char('a'), Modifiers::default());
    e.key(Key::Char('g'), ctrl);
    e.key(
        Key::Char('Q'),
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    e.key(Key::Char('g'), ctrl);
    e.key(Key::Escape, Modifiers::default());
    e.key(Key::Char('a'), Modifiers::default());
    assert_eq!(e.model.latex(), "\\alpha\\Theta a");
}
