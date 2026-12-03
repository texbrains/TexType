//! Characters of installed fonts measured as a browser canvas measured them for the formula engine (measureText at a
//! CSS font): the advance and the ink box of the outline, in em, from the first font of a CSS family list that has
//! the character. The engine sets text in such a font where its TeX fonts have no glyph (Chinese in `\text`); the
//! pictures then draw that text from the same installed fonts (`Pictures`).

use resvg::usvg::fontdb;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use std::collections::HashMap;
use std::sync::Mutex;

/// One character's measure at 1 em: as measureText's width and actualBoundingBox values, divided by the size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CharMetrics {
    pub width: f64,
    /// ink above the baseline (>= 0)
    pub ascent: f64,
    /// ink below the baseline (>= 0)
    pub descent: f64,
    /// ink right of the advance (>= 0)
    pub italic: f64,
    /// ink left of the origin (>= 0)
    pub left: f64,
}

/// The installed fonts and the characters measured so far.
pub struct TextMetrics {
    db: fontdb::Database,
    measured: Mutex<HashMap<(String, String, String), Option<CharMetrics>>>,
}

/// The families of a CSS font-family list, in order (quotes removed).
fn families(css: &str) -> Vec<String> {
    css.split(',')
        .map(|f| {
            f.trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string()
        })
        .filter(|f| !f.is_empty())
        .collect()
}

fn family(name: &str) -> Option<fontdb::Family<'_>> {
    Some(match name.to_ascii_lowercase().as_str() {
        "serif" => fontdb::Family::Serif,
        "sans-serif" => fontdb::Family::SansSerif,
        "monospace" => fontdb::Family::Monospace,
        "cursive" => fontdb::Family::Cursive,
        "fantasy" => fontdb::Family::Fantasy,
        // the Mac's system font aliases: the families after them name the fonts
        "-apple-system" | "blinkmacsystemfont" | "system-ui" => return None,
        _ => fontdb::Family::Name(name),
    })
}

/// The extreme points of an outline (control points included: they bound the curves).
#[derive(Default)]
struct Bounds {
    x_min: f32,
    x_max: f32,
    y_min: f32,
    y_max: f32,
    any: bool,
}

impl Bounds {
    fn add(&mut self, x: f32, y: f32) {
        if !self.any {
            (self.x_min, self.x_max, self.y_min, self.y_max, self.any) = (x, x, y, y, true);
            return;
        }
        self.x_min = self.x_min.min(x);
        self.x_max = self.x_max.max(x);
        self.y_min = self.y_min.min(y);
        self.y_max = self.y_max.max(y);
    }
}

impl OutlinePen for Bounds {
    fn move_to(&mut self, x: f32, y: f32) {
        self.add(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.add(x, y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.add(cx0, cy0);
        self.add(x, y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.add(cx0, cy0);
        self.add(cx1, cy1);
        self.add(x, y);
    }
    fn close(&mut self) {}
}

/// `text` in one face, if the face has every character: (width, ink box) in em.
fn measure_face(data: &[u8], index: u32, text: &str) -> Option<CharMetrics> {
    let font = FontRef::from_index(data, index).ok()?;
    let charmap = font.charmap();
    let upem = f64::from(
        font.metrics(Size::unscaled(), LocationRef::default())
            .units_per_em,
    );
    let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    let outlines = font.outline_glyphs();
    let (mut pen_x, mut ink) = (0.0f32, Bounds::default());
    for c in text.chars() {
        let glyph = charmap.map(c)?;
        if let Some(outline) = outlines.get(glyph) {
            let mut b = Bounds::default();
            if outline
                .draw(
                    DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                    &mut b,
                )
                .is_ok()
                && b.any
            {
                ink.add(pen_x + b.x_min, b.y_min);
                ink.add(pen_x + b.x_max, b.y_max);
            }
        }
        pen_x += metrics.advance_width(glyph).unwrap_or(0.0);
    }
    let em = |v: f32| f64::from(v) / upem;
    let width = em(pen_x);
    if !ink.any {
        return Some(CharMetrics {
            width,
            ..CharMetrics::default()
        });
    }
    Some(CharMetrics {
        width,
        ascent: em(ink.y_max).max(0.0),
        descent: (-em(ink.y_min)).max(0.0),
        italic: (em(ink.x_max) - width).max(0.0),
        left: (-em(ink.x_min)).max(0.0),
    })
}

impl TextMetrics {
    /// The fonts installed on this computer.
    pub fn system() -> TextMetrics {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        TextMetrics {
            db,
            measured: Mutex::default(),
        }
    }

    /// `text` set in the CSS font `family_list` (e.g. `"Microsoft YaHei", sans-serif`) with the style words
    /// `style` ("italic", "bold", both or ""): the first listed font that has every character, else any installed
    /// font that has them (a browser's fallback), else None.
    pub fn measure(&self, family_list: &str, text: &str, style: &str) -> Option<CharMetrics> {
        let key = (family_list.to_string(), text.to_string(), style.to_string());
        if let Some(m) = self.measured.lock().ok().and_then(|m| m.get(&key).copied()) {
            return m;
        }
        let words: Vec<&str> = style.split_whitespace().collect();
        let weight = if words.contains(&"bold") {
            fontdb::Weight::BOLD
        } else {
            fontdb::Weight::NORMAL
        };
        let slant = if words.contains(&"italic") {
            fontdb::Style::Italic
        } else {
            fontdb::Style::Normal
        };
        let mut found = None;
        for name in families(family_list) {
            let Some(f) = family(&name) else { continue };
            let query = fontdb::Query {
                families: &[f],
                weight,
                style: slant,
                stretch: fontdb::Stretch::Normal,
            };
            let Some(id) = self.db.query(&query) else {
                continue;
            };
            found = self
                .db
                .with_face_data(id, |data, index| measure_face(data, index, text))
                .flatten();
            if found.is_some() {
                break;
            }
        }
        if found.is_none() {
            found = self.db.faces().find_map(|face| {
                self.db
                    .with_face_data(face.id, |data, index| measure_face(data, index, text))
                    .flatten()
            });
        }
        if let Ok(mut m) = self.measured.lock() {
            m.insert(key, found);
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_lists_read_as_css_does() {
        assert_eq!(
            families("\"Microsoft YaHei\", 'SimSun', sans-serif"),
            ["Microsoft YaHei", "SimSun", "sans-serif"]
        );
    }
}
