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
