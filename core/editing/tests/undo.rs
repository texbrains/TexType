//! Undo and redo through the editor's keys: typed characters in a row are one step, a deletion another.

use editing::editor::{Editor, Key, Modifiers};
use typeset::render::EngineSvgOptions;

fn ctrl(shift: bool) -> Modifiers {
    Modifiers {
        ctrl: true,
        shift,
        alt: false,
    }
}

#[test]
fn ctrl_z_takes_back_a_deletion_then_the_typing_and_ctrl_y_redoes() {
    let mut e = Editor::from_latex("", EngineSvgOptions::default()).expect("an empty formula");
    for c in "x+1".chars() {
        e.key(Key::Char(c), Modifiers::default());
    }
    e.key(Key::Backspace, Modifiers::default());
    assert_eq!(e.model.latex(), "x+");
    e.key(Key::Char('z'), ctrl(false));
    assert_eq!(e.model.latex(), "x+1");
    assert_eq!(e.model.position(), 3);
    e.key(Key::Char('z'), ctrl(false));
    assert_eq!(e.model.latex(), "");
    e.key(Key::Char('y'), ctrl(false));
    assert_eq!(e.model.latex(), "x+1");
    e.key(Key::Char('z'), ctrl(true));
    assert_eq!(e.model.latex(), "x+");
}
