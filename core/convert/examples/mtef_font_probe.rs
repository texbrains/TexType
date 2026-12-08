//! Probe equations for characters MathType's import has no glyph for: each character alone, stored four ways, for
//! MathType to draw (the kit's render-safe.ps1): in the far-east text slot (`<hex>-fe`), in the Function style
//! (Times New Roman, `<hex>-fn`), and in a font of its own through a font style (`<hex>-cambria` Cambria Math,
//! `<hex>-segoe` Segoe UI Symbol).
//!   cargo run -p convert --example mtef_font_probe -- <out-dir> <hex>...

use convert::mathtype::mtef::{self, Record};
use convert::mathtype::write::from_mathml;

fn recode(records: &mut [Record], typeface: Option<i32>, code: u16) {
    for record in records {
        match record {
            Record::Char(c) => {
                if let Some(value) = typeface {
                    c.typeface.value = value;
                }
                c.mt_code = Some(code);
                c.encoded8 = None;
                c.encoded16 = None;
                c.options &= !0x34;
            }
            Record::Line(l) => recode(&mut l.content, typeface, code),
            _ => {}
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, codes) = args
        .split_first()
        .expect("usage: mtef_font_probe <out-dir> <hex>...");
    std::fs::create_dir_all(dir).unwrap();
    // a letter in a font of its own (Arial, through the first font style), renamed and recoded below
    let base = from_mathml(
        r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mi mathvariant="sans-serif">A</mi></math>"#,
        false,
    )
    .unwrap();
    for hex in codes {
        let code = u16::from_str_radix(hex, 16).expect("hex");
        for (name, typeface, font) in [
            ("fe", Some(12), None),
            ("fn", Some(2), None),
            ("cambria", None, Some("Cambria Math")),
            ("segoe", None, Some("Segoe UI Symbol")),
        ] {
            let mut model = base.clone();
            for record in &mut model.records {
                if let (Record::FontDef { name: n, .. }, Some(font)) = (&mut *record, font) {
                    if n.as_slice() == b"Arial" {
                        *n = font.as_bytes().to_vec();
                    }
                }
            }
            recode(&mut model.records, typeface, code);
            std::fs::write(format!("{dir}/{hex}-{name}.mtef"), mtef::write(&model)).unwrap();
        }
    }
}
