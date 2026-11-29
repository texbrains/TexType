//! A MathType equation as an add-in inserts it (convert::mathtype::equation): the object holds the written equation
//! at the size asked for, its picture is MathType's drawing of it, and an edit keeps the object's other streams.

use convert::mathtype::equation::{self, Drawn};
use convert::mathtype::picture::Fonts;
use convert::mathtype::{mtef, object};
use std::path::Path;
use std::sync::OnceLock;

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        Fonts::with_mathtype_fonts(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts"),
        )
        .expect("the bundled MathType fonts")
    })
}

const FRACTION: &str = "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>";

fn wmf_size(drawn: &Drawn) -> (i32, i32) {
    // the placeable header: key, handle, then left, top, right, bottom and units per inch
    let word = |at: usize| i16::from_le_bytes([drawn.picture[at], drawn.picture[at + 1]]) as i32;
    assert_eq!(
        &drawn.picture[..4],
        &[0xD7, 0xCD, 0xC6, 0x9A],
        "a placeable metafile"
    );
    (word(10) - word(6), word(12) - word(8))
}

#[test]
fn a_new_equation_is_written_drawn_and_read_back_at_its_size() {
    let drawn = equation::new(FRACTION, false, 10.5, fonts()).expect("drawn");
    let read = equation::read(&drawn.object).expect("read back");
    assert_eq!(read.size_pt, 10.5);
    assert!(read.mathml.contains("<mfrac>"), "{}", read.mathml);

    let (width, height) = wmf_size(&drawn);
    // the window's extent (height, width), as in MathType's pictures in documents: Word's PDF export needs it
    let mut extent = vec![5, 0, 0, 0, 0x0C, 0x02];
    extent.extend((height as u16).to_le_bytes());
    extent.extend((width as u16).to_le_bytes());
    assert!(drawn.picture.windows(extent.len()).any(|w| w == extent));
    assert_eq!(f64::from(width) / 32.0, drawn.width_pt);
    assert_eq!(f64::from(height) / 32.0, drawn.height_pt);
    assert!(drawn.depth_pt > 0.0 && drawn.depth_pt < drawn.height_pt);

    let larger = equation::new(FRACTION, false, 21.0, fonts()).expect("drawn");
    assert!(
        larger.height_pt > drawn.height_pt * 1.8,
        "twice the size, about twice as high: {} and {}",
        larger.height_pt,
        drawn.height_pt
    );
}

#[test]
fn display_and_inline_are_told_apart_in_the_equation() {
    let inline = equation::new(FRACTION, false, 12.0, fonts()).unwrap();
    let display = equation::new(FRACTION, true, 12.0, fonts()).unwrap();
    let options = |d: &Drawn| {
        mtef::from_equation_native(&object::equation_native(&d.object).unwrap())
            .unwrap()
            .equation_options
    };
    assert_eq!(options(&inline) & 1, 1);
    assert_eq!(options(&display) & 1, 0);
}

#[test]
fn an_edit_keeps_the_size_unless_another_is_asked_for() {
    let original = equation::new(FRACTION, false, 14.0, fonts()).unwrap();
    let same = equation::edited(
        &original.object,
        "<math><mfrac><mi>a</mi><mi>c</mi></mfrac></math>",
        false,
        14.0,
        fonts(),
    )
    .unwrap();
    let read = equation::read(&same.object).unwrap();
    assert_eq!(read.size_pt, 14.0);
    assert!(read.mathml.contains("<mi>c</mi>"), "{}", read.mathml);

    let unchanged = equation::edited(&original.object, FRACTION, false, 14.0, fonts()).unwrap();
    assert_eq!(
        object::equation_native(&unchanged.object).unwrap(),
        object::equation_native(&original.object).unwrap(),
        "an edit that changes nothing writes the same equation"
    );

    let resized = equation::edited(&original.object, FRACTION, false, 10.0, fonts()).unwrap();
    assert_eq!(equation::read(&resized.object).unwrap().size_pt, 10.0);
}

#[test]
fn a_character_mathtype_cannot_draw_is_refused() {
    let error = equation::new("<math><mo>\u{2A0F}</mo></math>", false, 12.0, fonts()).unwrap_err();
    assert!(error.contains("MathType has no character"), "{error}");
}
