//! The formula rows: Enter splits a row, Backspace at a row's start joins it to the row before, Up and Down move
//! between rows, a selection across rows is deleted or typed over as one, and undo goes back through all of it.

use editing::editor::{Key, Modifiers};
use editing::rows::{Point, Rows};
use typeset::render::EngineSvgOptions;

fn rows(latex: &str) -> Rows {
    Rows::new(latex, EngineSvgOptions::default()).expect("a formula")
}

fn plain() -> Modifiers {
    Modifiers::default()
}

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        ..Modifiers::default()
    }
}

fn type_text(r: &mut Rows, text: &str) {
    for c in text.chars() {
        r.key(Key::Char(c), plain());
    }
}

fn latex(r: &Rows) -> Vec<String> {
    r.rows.iter().map(|row| row.editor.model.latex()).collect()
}

fn caret(r: &Rows) -> (usize, usize) {
    (r.active, r.active_editor().model.position())
}

#[test]
fn enter_splits_the_row_at_the_caret_and_backspace_joins_it_again() {
    let mut r = rows("a+b");
    r.rows[0].editor.model.set_selection(2, 2);
    r.key(Key::Enter, plain());
    assert_eq!(latex(&r), ["a+", "b"]);
    assert_eq!(caret(&r), (1, 0));
    r.key(Key::Backspace, plain());
    assert_eq!(latex(&r), ["a+b"]);
    assert_eq!(caret(&r), (0, 2));
}

#[test]
fn enter_at_the_end_or_inside_a_structure_adds_an_empty_row() {
    let mut r = rows("x");
    r.key(Key::Enter, plain());
    assert_eq!(latex(&r), ["x", ""]);
    assert_eq!(caret(&r), (1, 0));
    let mut r = rows("\\frac{a}{b}");
    r.rows[0].editor.model.set_selection(2, 2);
    r.key(Key::Enter, plain());
    assert_eq!(latex(&r), ["\\frac{a}{b}", ""]);
}

#[test]
fn backspace_in_an_empty_row_removes_it() {
    let mut r = rows("x");
    r.key(Key::Enter, plain());
    r.key(Key::Backspace, plain());
    assert_eq!(latex(&r), ["x"]);
    assert_eq!(caret(&r), (0, 1));
}

#[test]
fn up_and_down_move_between_rows() {
    let mut r = rows("ab");
    r.key(Key::Enter, plain());
    type_text(&mut r, "c");
    r.key(Key::Up, plain());
    assert_eq!(caret(&r), (0, 1));
    r.key(Key::Down, plain());
    assert_eq!(caret(&r), (1, 1));
    r.key(Key::Down, plain());
    assert_eq!(caret(&r), (1, 1));
}

#[test]
fn undo_goes_back_through_typing_and_rows() {
    let mut r = rows("");
    type_text(&mut r, "ab");
    r.key(Key::Enter, plain());
    type_text(&mut r, "c");
    assert_eq!(latex(&r), ["ab", "c"]);
    r.key(Key::Char('z'), ctrl());
    assert_eq!(latex(&r), ["ab", ""]);
    r.key(Key::Char('z'), ctrl());
    assert_eq!(latex(&r), ["ab"]);
    r.key(Key::Char('z'), ctrl());
    assert_eq!(latex(&r), [""]);
    r.key(Key::Char('y'), ctrl());
    r.key(Key::Char('y'), ctrl());
    assert_eq!(latex(&r), ["ab", ""]);
    assert_eq!(caret(&r), (1, 0));
}

#[test]
fn a_selection_across_rows_is_deleted_or_typed_over_as_one_step() {
    let mut r = rows("ab");
    r.key(Key::Enter, plain());
    type_text(&mut r, "cd");
    r.key(Key::Enter, plain());
    type_text(&mut r, "ef");
    // from after a to after e
    r.select_rows(Point { row: 0, offset: 1 }, Point { row: 2, offset: 1 });
    r.key(Key::Backspace, plain());
    assert_eq!(latex(&r), ["af"]);
    assert_eq!(caret(&r), (0, 1));
    r.key(Key::Char('z'), ctrl());
    assert_eq!(latex(&r), ["ab", "cd", "ef"]);
    r.select_rows(Point { row: 0, offset: 1 }, Point { row: 1, offset: 2 });
    type_text(&mut r, "x");
    assert_eq!(latex(&r), ["ax", "ef"]);
    r.key(Key::Char('z'), ctrl());
    assert_eq!(latex(&r), ["ab", "cd", "ef"]);
}

#[test]
fn select_all_then_typing_replaces_every_row() {
    let mut r = rows("a");
    r.key(Key::Enter, plain());
    type_text(&mut r, "b");
    r.key(Key::Char('a'), ctrl());
    type_text(&mut r, "y");
    assert_eq!(latex(&r), ["y"]);
}

#[test]
fn an_end_inside_a_structure_takes_the_whole_structure() {
    let mut r = rows("x");
    r.key(Key::Enter, plain());
    r.rows[1].editor.set_value("\\frac{a}{b}+c");
    // the focus inside the numerator: the selection runs to after the fraction
    r.select_rows(Point { row: 0, offset: 0 }, Point { row: 1, offset: 2 });
    let (_, end) = r.across_range().expect("a selection across rows");
    assert_eq!(end.row, 1);
    assert_eq!(
        r.rows[1].editor.model.latex_of(0, end.offset, true),
        "\\frac{a}{b}"
    );
}

#[test]
fn several_rows_are_one_aligned_formula() {
    let mut r = rows("a=1");
    r.key(Key::Enter, plain());
    type_text(&mut r, "b=2");
    assert_eq!(r.latex(), "\\begin{aligned}&a=1\\\\&b=2\\end{aligned}");
}

/// A point of the rows' area: between the glyphs around a stop, on the formula's baseline (slightly above it).
fn at(r: &Rows, row: usize, offset: usize) -> (f64, f64) {
    let frames = r.frames();
    let f = &frames[row];
    let px = r.px_per_sp();
    let stops = &r.rows[row]
        .editor
        .model
        .geometry
        .as_ref()
        .expect("laid out")
        .stops;
    let x = stops[offset].as_ref().expect("a stop").x;
    (f.x + x * px, f.baseline - 2.0)
}

/// The middle of the glyphs between two stops.
fn between(r: &Rows, row: usize, a: usize, b: usize) -> (f64, f64) {
    let (x0, y) = at(r, row, a);
    let (x1, _) = at(r, row, b);
    ((x0 + x1) / 2.0, y)
}

#[test]
fn a_drag_from_one_row_into_another_selects_across_rows() {
    let mut r = rows("abc");
    r.key(Key::Enter, plain());
    type_text(&mut r, "def");
    let (x0, y0) = at(&r, 0, 1);
    let (x1, y1) = at(&r, 1, 2);
    r.press(x0, y0, 1, false);
    r.drag(x1, y1);
    r.release(x1, y1, false);
    let (start, end) = r.across_range().expect("a selection across rows");
    assert_eq!((start.row, start.offset, end.row, end.offset), (0, 1, 1, 2));
    assert_eq!(r.active, 1);
    // a press elsewhere ends it
    let (x, y) = at(&r, 0, 3);
    r.press(x, y, 1, false);
    assert!(r.across_range().is_none());
    assert_eq!(caret(&r), (0, 3));
}

#[test]
fn shift_press_selects_from_the_caret_across_rows() {
    let mut r = rows("abc");
    r.key(Key::Enter, plain());
    type_text(&mut r, "def");
    r.key(Key::Up, plain());
    let (x, y) = at(&r, 1, 1);
    r.press(x, y, 1, true);
    let (start, end) = r.across_range().expect("a selection across rows");
    assert_eq!((start.row, start.offset, end.row, end.offset), (0, 3, 1, 1));
}

#[test]
fn a_selection_dragged_within_its_formula_moves_and_ctrl_copies_it() {
    let mut r = rows("ab+c");
    r.rows[0].editor.model.set_selection(0, 1);
    let (x, y) = between(&r, 0, 0, 1);
    r.press(x, y, 1, false);
    let (tx, ty) = at(&r, 0, 4);
    r.drag(tx, ty);
    r.release(tx, ty, false);
    assert_eq!(latex(&r), ["b+ca"]);
    assert_eq!(r.active_editor().model.range(), (3, 4));
    r.key(Key::Char('z'), ctrl());
    assert_eq!(latex(&r), ["ab+c"]);
    r.rows[0].editor.model.set_selection(0, 1);
    let (x, y) = between(&r, 0, 0, 1);
    r.press(x, y, 1, false);
    r.drag(tx, ty);
    r.release(tx, ty, true);
    assert_eq!(latex(&r), ["ab+ca"]);
}

#[test]
fn a_drag_let_go_on_the_selection_is_a_click_there() {
    let mut r = rows("abc");
    r.rows[0].editor.model.set_selection(0, 2);
    let (x, y) = between(&r, 0, 0, 1);
    r.press(x, y, 1, false);
    r.release(x, y, false);
    assert_eq!(latex(&r), ["abc"]);
    assert!(r.active_editor().model.selection_is_collapsed());
}

#[test]
fn a_selection_dragged_into_another_row_moves_there() {
    let mut r = rows("ab");
    r.key(Key::Enter, plain());
    type_text(&mut r, "cd");
    r.key(Key::Up, plain());
    r.rows[0].editor.model.set_selection(0, 1);
    let (x, y) = between(&r, 0, 0, 1);
    r.press(x, y, 1, false);
    let (tx, ty) = at(&r, 1, 1);
    r.drag(tx, ty);
    r.release(tx, ty, false);
    assert_eq!(latex(&r), ["b", "cad"]);
    assert_eq!(r.active, 1);
    r.key(Key::Char('z'), ctrl());
    assert_eq!(latex(&r), ["ab", "cd"]);
}

#[test]
fn a_selection_across_rows_dropped_at_a_row_s_top_level_stays_rows() {
    let mut r = rows("ab");
    r.key(Key::Enter, plain());
    type_text(&mut r, "cd");
    r.key(Key::Enter, plain());
    type_text(&mut r, "xy");
    // b and c across the first two rows, dropped between x and y
    r.select_rows(Point { row: 0, offset: 1 }, Point { row: 1, offset: 1 });
    let (x, y) = between(&r, 0, 1, 2);
    r.press(x, y, 1, false);
    let (tx, ty) = at(&r, 2, 1);
    r.drag(tx, ty);
    r.release(tx, ty, false);
    assert_eq!(latex(&r), ["ad", "xb", "cy"]);
    let (start, end) = r.across_range().expect("the dropped rows selected");
    assert_eq!((start.row, start.offset, end.row, end.offset), (1, 1, 2, 1));
}

#[test]
fn a_copy_carries_latex_text_for_other_programs_and_mathml() {
    let r = rows("x^2");
    let c = r.copy();
    assert_eq!(c.latex.as_deref(), Some("x^2"));
    assert_eq!(c.text, "$$\n  x^2\n$$");
    assert!(c.mathml.expect("MathML").contains("<msup>"));
    assert_eq!(c.rows, None);
}

#[test]
fn rows_copied_and_pasted_come_back_as_the_same_rows() {
    let mut r = rows("a+1");
    r.key(Key::Enter, plain());
    type_text(&mut r, "b+2");
    r.key(Key::Char('a'), ctrl());
    let c = r.copy();
    assert_eq!(c.latex.as_deref(), Some("a+1\nb+2"));
    assert_eq!(c.text, "$$\n  a+1\n$$\n\n$$\n  b+2\n$$");
    let json = c.rows.expect("the rows");
    let mut other = rows("");
    other.paste(editing::rows::Pasted {
        rows: Some(&json),
        latex: c.latex.as_deref(),
        text: Some(&c.text),
    });
    assert_eq!(latex(&other), ["a+1", "b+2"]);
    assert_eq!(caret(&other), (1, 3));
    // pasted inside a row: the first row joins the text before the caret, the last the text after it
    let mut inside = rows("xy");
    inside.rows[0].editor.model.set_selection(1, 1);
    inside.paste(editing::rows::Pasted {
        rows: Some(&json),
        ..Default::default()
    });
    assert_eq!(latex(&inside), ["xa+1", "b+2y"]);
    assert_eq!(caret(&inside), (1, 3));
}

#[test]
fn cut_across_rows_joins_them_and_pasted_text_loses_its_dollars() {
    let mut r = rows("ab");
    r.key(Key::Enter, plain());
    type_text(&mut r, "cd");
    r.select_rows(Point { row: 0, offset: 1 }, Point { row: 1, offset: 1 });
    let c = r.cut();
    assert_eq!(c.latex.as_deref(), Some("b\nc"));
    assert_eq!(latex(&r), ["ad"]);
    r.paste(editing::rows::Pasted {
        text: Some(" $x^2$ "),
        ..Default::default()
    });
    assert_eq!(latex(&r), ["ax^2d"]);
    r.key(Key::Char('z'), ctrl());
    assert_eq!(latex(&r), ["ad"]);
}

#[test]
fn alignment_points_line_up_across_rows() {
    let mut r = rows("");
    r.settings.align_rows = true;
    r.apply_settings();
    type_text(&mut r, "a&=b");
    r.key(Key::Enter, plain());
    type_text(&mut r, "xyz&=1");
    assert_eq!(
        latex(&r),
        [
            format!("a{}=b", editing::rows::ALIGNMENT_MARKER),
            format!("xyz{}=1", editing::rows::ALIGNMENT_MARKER)
        ]
    );
    let frames = r.frames();
    // where each row's marker is drawn
    let drawn: Vec<f64> = frames
        .iter()
        .map(|f| f.x + f.shifted(f.shifts[0].0, false))
        .collect();
    assert!((drawn[0] - drawn[1]).abs() < 0.01, "{drawn:?}");
    // the shorter left part stands further right
    assert!(frames[0].x > frames[1].x);
}

#[test]
fn a_selection_is_one_box_per_slot() {
    // \int_0^1 \frac{x^2}{2} dx selected whole: one box, not one per item
    let mut r = rows("\\int_0^1\\frac{x^2}{2}dx");
    let last = r.rows[0].editor.model.last_offset();
    r.rows[0].editor.model.set_selection(0, last);
    assert_eq!(
        editing::shapes::selection_boxes(&r.rows[0].editor.model).len(),
        1
    );
}

#[test]
fn copy_all_takes_every_row_whatever_is_selected() {
    let mut r = rows("a+1");
    r.rows[0].editor.model.set_selection(0, 1);
    assert_eq!(r.copy_all().latex.as_deref(), Some("a+1"));
    r.key(Key::End, plain());
    r.key(Key::Enter, plain());
    type_text(&mut r, "b");
    assert_eq!(latex(&r), ["a+1", "b"]);
    let c = r.copy_all();
    assert_eq!(c.latex.as_deref(), Some("a+1\nb"));
    assert!(c.rows.is_some());
}

#[test]
fn a_script_is_left_by_itself_only_when_the_settings_say_so() {
    // left by itself (the editor's own default, the editing corpus's behaviour): what follows goes after the script
    let mut r = rows("");
    type_text(&mut r, "x^2+y_1+");
    assert_eq!(latex(&r), ["x^2+y_1+"]);
    // kept (the user's default since 2026-12-08): what follows stays in the script until the caret leaves it
    let mut r = rows("");
    r.settings.auto_exit_superscript = false;
    r.settings.auto_exit_subscript = false;
    r.apply_settings();
    type_text(&mut r, "x^2+");
    assert_eq!(latex(&r), ["x^{2+}"]);
    r.key(Key::Right, plain());
    type_text(&mut r, "y_1");
    r.key(Key::Right, plain());
    type_text(&mut r, "=");
    assert_eq!(latex(&r), ["x^{2+}y_1="]);
    // each script on its own: the superscript left, the subscript kept
    let mut r = rows("");
    r.settings.auto_exit_subscript = false;
    r.apply_settings();
    type_text(&mut r, "x^2+y_12");
    assert_eq!(latex(&r), ["x^2+y_{12}"]);
}

#[test]
fn a_backslash_an_input_method_commits_starts_a_command_as_the_key_does() {
    // Windows' input methods hand `\` and letters over as committed text: they are the keys, not literal symbols
    let mut r = rows("g");
    r.commit_text("\\");
    assert_eq!(
        r.active_editor().model.mode(),
        editing::model::Mode::Latex,
        "a command is being typed"
    );
    r.commit_text("infty");
    r.key(Key::Char(' '), plain());
    assert_eq!(latex(&r), ["g\\infty"]);
    // text no key types (an input method's Chinese) is typed as it is
    let mut r = rows("");
    r.commit_text("\u{4e2d}");
    assert_ne!(latex(&r), [""]);
    assert_ne!(r.active_editor().model.mode(), editing::model::Mode::Latex);
}

#[test]
fn a_backslash_after_a_finished_command_starts_the_next_command() {
    // the owner's video (12-09): \int picked from the candidates, then \sum; the first backslash and the second made the
    // symbol sequence `\\`, which put the formula back to before \int and wrote \backslash
    let picked = |r: &mut Rows| {
        let plain = r
            .active_editor()
            .candidates()
            .and_then(|(list, _, _)| list.iter().position(|c| c.latex == "\\int"))
            .expect("\\int among the candidates");
        r.edit(|e| e.pick_candidate(plain));
    };
    let mut r = rows("\\alpha+\\beta+");
    let last = r.active_editor().model.last_offset();
    r.rows[0].editor.model.set_selection(last, last);
    type_text(&mut r, "\\int");
    picked(&mut r);
    assert_eq!(latex(&r), ["\\alpha+\\beta+\\int"]);
    type_text(&mut r, "\\sum");
    assert_eq!(
        r.active_editor().model.mode(),
        editing::model::Mode::Latex,
        "\\sum is a command being typed"
    );
    r.key(Key::Char(' '), plain());
    let written = r.latex();
    assert!(
        written.starts_with("\\alpha+\\beta+\\int\\sum"),
        "{written}"
    );
    // a command finished with Space, then another
    let mut r = rows("");
    type_text(&mut r, "\\alpha \\beta ");
    assert_eq!(latex(&r), ["\\alpha\\beta"]);
}

#[test]
fn typing_judges_only_the_row_typed_in() {
    // an opened formula keeps its letters where nothing is typed (plan A, 2026-12-09): the word typed on the main row
    // becomes \cos, the sin inside the root stays as it was written
    let mut r = rows("\\sqrt{sin}+");
    let last = r.active_editor().model.last_offset();
    r.rows[0].editor.model.set_selection(last, last);
    type_text(&mut r, "cos+");
    let written = &latex(&r)[0];
    assert!(written.starts_with("\\sqrt{sin}+"), "{written}");
    assert!(written.contains("\\cos"), "{written}");
}

#[test]
fn a_space_typed_last_stays_a_space_in_the_formula() {
    // the space is `\ `: trimmed off, the formula ended in a lone `\` that Word drew as ∖ (the owner's report 12-09)
    let mut r = rows("a");
    r.key(Key::Char(' '), plain());
    assert_eq!(r.latex(), "a\\ ");
    // a line break `\\` with spaces after it loses the spaces
    assert_eq!(rows("a\\\\  ").latex(), "a\\\\");
}
