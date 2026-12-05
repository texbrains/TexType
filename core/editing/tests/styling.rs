//! The style buttons on a selection give the LaTeX today's editor gives (recorded from its page with the same
//! formula, selection and button).

use editing::editor::Editor;
use editing::styling::SelectionStyle;
use typeset::render::EngineSvgOptions;

fn styled(latex: &str, anchor: usize, position: usize, style: SelectionStyle) -> String {
    let mut e = Editor::from_latex(latex, EngineSvgOptions::default()).expect("a formula");
    e.model.set_selection(anchor, position);
    assert!(
        e.style_selection(style),
        "{latex}: the button did something"
    );
    e.model.latex()
}

#[test]
fn bold_and_italic_toggle_the_selection_s_font() {
    assert_eq!(styled("xy", 0, 2, SelectionStyle::Bold), "\\bm{xy}");
    assert_eq!(styled("xy", 0, 1, SelectionStyle::Italic), "\\mathrm{x}y");
    assert_eq!(styled("c^3", 1, 4, SelectionStyle::Bold), "c^{\\bm{3}}");
    assert_eq!(
        styled("\\alpha+1", 0, 3, SelectionStyle::Bold),
        "\\bm{\\alpha+1}"
    );
    assert_eq!(
        styled("\\text{ab}", 0, 2, SelectionStyle::Italic),
        "\\textmd{\\textit{ab}}"
    );
}

#[test]
fn a_colour_goes_on_the_selection_and_onto_a_script_chosen_without_its_base() {
    assert_eq!(
        styled("xy", 0, 1, SelectionStyle::Color(Some("#d7170b".into()))),
        "\\textcolor{#d7170b}{x}y"
    );
    assert_eq!(
        styled("c^3", 1, 4, SelectionStyle::Color(Some("#1f6feb".into()))),
        "c^{\\textcolor{#1f6feb}{3}}"
    );
    assert_eq!(
        styled(
            "x+y",
            0,
            3,
            SelectionStyle::Background(Some("#ffe08a".into()))
        ),
        "\\colorbox{#ffe08a}{$ x+y $}"
    );
}
