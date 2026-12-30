//! Output for consumers that need all glyphs, without an editor or a font callback.
use typeset::fonts::Fonts;
use typeset::render::{layout_view, layout_with_fonts, EngineSvgOptions};

#[test]
fn strict_layout_rejects_partial_text_instead_of_dropping_a_character() {
    let fonts = Fonts::new(fontdb::Database::new());
    let opts = EngineSvgOptions::default();
    for input in [r"\text{A中B}", r"\text{中}", r"\text{中} x \ge 0"] {
        let error = layout_with_fonts(input, &opts, &fonts).expect_err("no font covers 中");
        assert!(error.contains("U+4E2D"), "{error}");
    }
    layout_with_fonts(r"\text{AB}", &opts, &fonts).expect("built-in letters still work");
}

#[test]
fn builtin_layout_is_identical_and_has_a_logical_advance() {
    let fonts = Fonts::new(fontdb::Database::new());
    let opts = EngineSvgOptions::default();
    for input in [
        r"A",
        r"\frac{a}{b}",
        r"\sum_{i=1}^n i",
        r"\begin{aligned}a&=b\\c&=d\end{aligned}",
    ] {
        let v = layout_with_fonts(input, &opts, &fonts).expect("built-in shapes");
        assert_eq!(v, layout_view(input, &opts).expect("editor view"));
        let b = typeset::render::layout_formula(input, &opts).expect("box");
        assert_eq!(v.advance, b.width as f64 * (opts.font_size_px / 655360.));
    }
}
