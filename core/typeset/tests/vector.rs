//! Output for consumers that need all glyphs, without an editor or a font callback.
use typeset::fonts::Fonts;
use typeset::render::{layout_view, layout_with_fonts, EngineSvgOptions};
use typeset::view::{Item, PathCommand};

fn variable_font() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/NotoSansSC-subset.ttf").to_vec());
    db
}

#[test]
fn placeholder_faces_never_supply_text_even_when_preferred() {
    let mut db = variable_font();
    let mut placeholder = db.faces().next().unwrap().clone();
    placeholder.post_script_name = "LastResort".into();
    placeholder.families[0].0 = "Placeholder".into();
    let mut only = fontdb::Database::new();
    only.push_face_info(placeholder.clone());
    assert!(Fonts::new(only).shape("", "中", "").is_err());
    let id = db.push_face_info(placeholder);
    let run = Fonts::new(db).shape("Placeholder", "中", "").unwrap();
    assert_ne!(run.glyphs[0].face, id);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_system_fallback_reports_unassigned_codepoints() {
    assert!(Fonts::system().shape("", "\u{378}", "").is_err());
}

#[test]
fn each_box_keeps_the_color_changes_in_its_native_text() {
    let fonts = Fonts::new(variable_font());
    for input in [
        r"\mbox{中\textcolor{red}{文}}",
        r"\fbox{中\textcolor{red}{文}}",
        r"\colorbox{yellow}{中\textcolor{red}{文}}",
        r"\fcolorbox{black}{yellow}{中\textcolor{red}{文}}",
        r"x\tag{中\textcolor{red}{文}}",
        r"\begin{align}x&=1\\\intertext{中\textcolor{red}{文}}y&=2\end{align}",
    ] {
        let view = layout_with_fonts(input, &Default::default(), &fonts).unwrap();
        let runs: Vec<_> = view
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text { text, color, .. } => Some((text.as_str(), color.as_deref())),
                _ => None,
            })
            .collect();
        assert_eq!(runs.len(), 2, "{input}: {runs:?}");
        assert_eq!(runs[0], ("中", None), "{input}");
        assert_eq!(runs[1].0, "文");
        assert_eq!(
            runs[1].1,
            typeset::parse::color::default_color_map("red").as_deref(),
            "{input}"
        );
    }
}

#[test]
fn variable_weight_changes_the_ink_and_keeps_the_regular_cache_intact() {
    let fonts = Fonts::new(variable_font());
    let regular = fonts.shape("Noto Sans SC", "中", "").unwrap();
    let bold = fonts.shape("Noto Sans SC", "中", "bold").unwrap();
    // The first contour starts at x=105 at the default Thin instance.
    for (run, weight, expected_x) in [(&regular, 400, 96.), (&bold, 700, 88.)] {
        assert_eq!(run.glyphs[0].weight, weight);
        let PathCommand::Move(x, _) = run.glyphs[0].commands[0] else {
            panic!("missing first contour")
        };
        assert!((x - expected_x).abs() < 1., "weight {weight}: x={x}");
    }
    let view = layout_with_fonts(r"\textbf{中}", &Default::default(), &fonts).unwrap();
    let [Item::Text {
        run: Some(run),
        bold: true,
        ..
    }] = view.items.as_slice()
    else {
        panic!("expected one bold native run");
    };
    assert_eq!(run.as_ref(), &bold);
    assert_eq!(regular, fonts.shape("Noto Sans SC", "中", "").unwrap());
}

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
