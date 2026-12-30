//! Native text in a drawing. Resolve whole graphemes, shape adjacent ones together and
//! take the outlines from the same face that supplied the advances.

use crate::tfm::NativeMetrics;
use crate::view::PathCommand;
pub use fontdb::ID as FaceId;
use fontdb::{Database, Family, Query, Style, Weight};
use harfrust::font::Blob;
use harfrust::{unicode, Buffer, Script, ShapeOptions, ShaperFont};
use skrifa::font::glyph::outline::{ControlBoundsSink, DrawOptions, PathSink};
use skrifa::{raw::TableProvider, DrawMemory, Font, FontRef, GlyphId, MetadataProvider};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use unicode_segmentation::UnicodeSegmentation;

/// A single line at 1 em. The baseline starts at (0, 0), with y increasing downwards.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub metrics: NativeMetrics,
    pub glyphs: Vec<Glyph>,
}

/// One positioned glyph. The commands are in font units, y up. Apply (scale, -scale)
/// before translating to (x, y). A space has an advance but no ink.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub commands: Arc<[PathCommand]>,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub face: FaceId,
    /// Requested CSS weight. It identifies the instance together with the face.
    pub weight: u16,
    pub id: u32,
    /// UTF-8 byte offset of the start of the source cluster in the input.
    pub cluster: usize,
}

/// A fixed set of fonts, shared by layout workers. Load only the faces in use.
pub struct Fonts {
    db: OnceLock<Database>,
    cache: Mutex<Cache>,
}

#[derive(Default)]
struct Cache {
    files: HashMap<PathBuf, Blob>,
    faces: HashMap<(FaceId, u16), Arc<Face>>,
}

struct Face {
    font: Font,
    outlines: Mutex<HashMap<u32, Outline>>,
}

struct Outline {
    commands: Arc<[PathCommand]>,
    bounds: ControlBoundsSink,
}

impl Fonts {
    /// Defer scanning installed fonts until a layout needs native text.
    pub fn system() -> Self {
        Self {
            db: OnceLock::new(),
            cache: Mutex::default(),
        }
    }

    pub fn new(db: Database) -> Self {
        Self {
            db: OnceLock::from(db),
            cache: Mutex::default(),
        }
    }

    fn db(&self) -> &Database {
        self.db.get_or_init(|| {
            let mut db = Database::new();
            db.load_system_fonts();
            db
        })
    }

    /// The selected face's primary family, suitable for an editable text export.
    pub fn family_name(&self, face: FaceId) -> Option<&str> {
        Some(&self.db().face(face)?.families.first()?.0)
    }

    /// Read the same bytes held by the shaper, including when the font on disk has changed.
    pub fn with_face_data<T>(&self, face: FaceId, f: impl FnOnce(&[u8], u32) -> T) -> Option<T> {
        let loaded = self.face(face, Weight::NORMAL.0)?;
        let harfrust::font::Source::Blob(bytes) = loaded.font.source() else {
            unreachable!("fontdb supplies only byte buffers")
        };
        Some(f(bytes, self.db().face(face)?.index))
    }

    fn face(&self, id: FaceId, weight: u16) -> Option<Arc<Face>> {
        let mut cache = self.cache.lock().expect("font cache is not poisoned");
        if let Some(face) = cache.faces.get(&(id, weight)) {
            return Some(face.clone());
        }
        let (source, index) = self.db().face_source(id)?;
        let bytes = match source {
            fontdb::Source::Binary(bytes) | fontdb::Source::SharedFile(_, bytes) => {
                Blob::Shared(bytes)
            }
            fontdb::Source::File(path) => {
                // All faces in a collection use the same snapshot, including for embedding.
                if let Some(blob) = cache.files.get(&path) {
                    blob.clone()
                } else {
                    let blob = self
                        .db()
                        .with_face_data(id, |data, _| Blob::from(data.to_vec()))?;
                    cache.files.insert(path, blob.clone());
                    blob
                }
            }
        };
        let face = Arc::new(Face {
            font: Font::new(bytes, index)?
                .instance_builder()
                .variations([("wght", f32::from(weight))])
                .build(),
            outlines: Mutex::default(),
        });
        cache.faces.insert((id, weight), face.clone());
        Some(face)
    }

    /// Shape a line with CSS families in preference order and style words "bold" and
    /// "italic". Each script is shaped in its own direction, in input run order.
    pub fn shape(&self, family: &str, text: &str, style: &str) -> Result<Run, String> {
        let mut result = Run::default();
        let mut right = 0.0_f64;
        let has = |word| style.split_whitespace().any(|w| w == word);
        let query = Query {
            weight: if has("bold") {
                Weight::BOLD
            } else {
                Weight::NORMAL
            },
            style: if has("italic") {
                Style::Italic
            } else {
                Style::Normal
            },
            ..Query::default()
        };
        let preferred = self.preferred(family, query);
        let mut start = 0;
        let mut last = None;
        let mut script = None;
        for (offset, cluster) in text.grapheme_indices(true) {
            let id = self.select(&preferred, query, cluster, offset)?;
            let next = cluster
                .chars()
                .map(|c| unicode::script(c as u32))
                .find(|s| !matches!(*s, Script::COMMON | Script::INHERITED | Script::UNKNOWN));
            if let Some(prev) = last {
                if id != prev || script.zip(next).is_some_and(|(a, b)| a != b) {
                    right = right.max(self.append(
                        &mut result,
                        prev,
                        query.weight.0,
                        &text[start..offset],
                        start,
                    )?);
                    start = offset;
                    script = None;
                }
            }
            last = Some(id);
            script = script.or(next);
        }
        if let Some(id) = last {
            right =
                right.max(self.append(&mut result, id, query.weight.0, &text[start..], start)?);
        }
        result.metrics.italic = (right - result.metrics.width).max(0.);
        Ok(result)
    }

    fn preferred(&self, family: &str, query: Query<'_>) -> Vec<FaceId> {
        let mut ids = Vec::new();
        for raw in family.split(',') {
            let name = raw.trim().trim_matches(['"', '\'']);
            let family = match name.to_ascii_lowercase().as_str() {
                "serif" => Family::Serif,
                "sans-serif" => Family::SansSerif,
                "monospace" => Family::Monospace,
                "cursive" => Family::Cursive,
                "fantasy" => Family::Fantasy,
                "" | "-apple-system" | "blinkmacsystemfont" | "system-ui" => continue,
                _ => Family::Name(name),
            };
            if let Some(id) = self.db().query(&Query {
                families: &[family],
                ..query
            }) {
                ids.push(id);
            }
        }
        ids
    }

    fn select(
        &self,
        preferred: &[FaceId],
        query: Query<'_>,
        cluster: &str,
        offset: usize,
    ) -> Result<FaceId, String> {
        let first = cluster.chars().next().expect("a grapheme is not empty");
        let db = self.db();
        // On fallback, prefer the requested style over the file enumeration order.
        let fallback = [true, false].into_iter().flat_map(|matched| {
            db.faces()
                .filter(move |f| (f.weight == query.weight && f.style == query.style) == matched)
                .map(|f| f.id)
                .filter(|id| !preferred.contains(id))
        });
        for id in preferred.iter().copied().chain(fallback) {
            // LastResort maps unassigned code points to generic boxes on macOS.
            if db
                .face(id)
                .is_some_and(|face| face.post_script_name == "LastResort")
            {
                continue;
            }
            // Probe the character map without retaining every installed font on a miss.
            let loaded = self
                .cache
                .lock()
                .expect("font cache is not poisoned")
                .faces
                .get(&(id, query.weight.0))
                .cloned();
            let face = if let Some(face) = loaded {
                if face.font.charmap().map_unicode(first).is_none() {
                    continue;
                }
                face
            } else {
                let glyph = db
                    .with_face_data(id, |data, index| {
                        let font = FontRef::from_index(data, index).ok()?;
                        // Bitmap strikes (e.g. Apple Color Emoji) can map to empty outlines.
                        if font.sbix().is_ok() || font.cbdt().is_ok() {
                            return None;
                        }
                        font.charmap().map(first)
                    })
                    .flatten();
                if glyph.is_none() {
                    continue;
                }
                self.face(id, query.weight.0)
                    .ok_or_else(|| format!("Cannot read font {id}."))?
            };
            // A mark can compose with its base even when it has no standalone glyph.
            if cluster.len() == first.len_utf8()
                || shape(&face.font, cluster)?
                    .glyph_infos()
                    .iter()
                    .all(|g| g.glyph_id != 0)
            {
                return Ok(id);
            }
        }
        Err(missing(cluster, offset))
    }

    fn append(
        &self,
        run: &mut Run,
        id: FaceId,
        weight: u16,
        text: &str,
        start: usize,
    ) -> Result<f64, String> {
        let face = self
            .face(id, weight)
            .ok_or_else(|| format!("Cannot read font {id}."))?;
        let buffer = shape(&face.font, text)?;
        let scale = 1. / f64::from(face.font.units_per_em());
        let mut cache = face.outlines.lock().expect("outline cache is not poisoned");
        let mut right = 0.0_f64;
        let m = &mut run.metrics;
        for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
            let offset = info.cluster as usize;
            let cluster = start + offset;
            if info.glyph_id == 0 {
                return Err(missing(
                    text[offset..].graphemes(true).next().expect("cluster"),
                    cluster,
                ));
            }
            let outline = match cache.entry(info.glyph_id) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(outline(&face.font, info.glyph_id)?)
                }
            };
            let x = m.width + f64::from(pos.x_offset) * scale;
            let y = -f64::from(pos.y_offset) * scale;
            if let Some(b) = outline.bounds.bounding_box() {
                m.left = m.left.max(-x - f64::from(b.x_min) * scale);
                right = right.max(x + f64::from(b.x_max) * scale);
                m.ascent = m.ascent.max(f64::from(b.y_max) * scale - y);
                m.descent = m.descent.max(y - f64::from(b.y_min) * scale);
            }
            run.glyphs.push(Glyph {
                commands: outline.commands.clone(),
                x,
                y,
                scale,
                face: id,
                weight,
                id: info.glyph_id,
                cluster,
            });
            m.width += f64::from(pos.x_advance) * scale;
        }
        Ok(right)
    }
}

fn missing(cluster: &str, offset: usize) -> String {
    let chars = cluster
        .chars()
        .map(|c| format!("U+{:04X}", c as u32))
        .collect::<Vec<_>>();
    format!("No font covers {} at byte {offset}.", chars.join(" "))
}

fn shape(font: &Font, text: &str) -> Result<Buffer, String> {
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    harfrust::shape(&ShaperFont::new(font), &mut buffer, ShapeOptions::new())
        .map_err(|e| e.to_string())?;
    if !buffer.allocation_successful() {
        return Err("Text shaping exceeded the buffer limit.".into());
    }
    Ok(buffer)
}

fn outline(font: &Font, id: u32) -> Result<Outline, String> {
    let glyph = font
        .outline_glyphs()
        .get(GlyphId::new(id))
        .ok_or_else(|| format!("No outline for glyph {id}."))?;
    let mut path = Path::default();
    glyph
        .draw(&DrawOptions::new(), DrawMemory::Scratch, &mut path)
        .map_err(|e| format!("Cannot draw glyph {id}: {e}"))?;
    Ok(Outline {
        commands: path.commands.into(),
        bounds: path.bounds,
    })
}

#[derive(Default)]
struct Path {
    commands: Vec<PathCommand>,
    bounds: ControlBoundsSink,
}

impl PathSink for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.bounds.move_to(x, y);
        self.commands.push(PathCommand::Move(x.into(), y.into()));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.bounds.line_to(x, y);
        self.commands.push(PathCommand::Line(x.into(), y.into()));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.bounds.quad_to(a, b, x, y);
        self.commands
            .push(PathCommand::Quad(a.into(), b.into(), x.into(), y.into()));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.bounds.curve_to(a, b, c, d, x, y);
        self.commands.push(PathCommand::Cubic(
            a.into(),
            b.into(),
            c.into(),
            d.into(),
            x.into(),
            y.into(),
        ));
    }
    fn close(&mut self) {
        self.commands.push(PathCommand::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Resolve fixtures through the shared font index, independently of installed fonts.
    fn fixture(style: &str) -> Vec<u8> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts");
        let index = std::fs::read_to_string(dir.join("index.txt")).unwrap();
        let file = index
            .lines()
            .find_map(|line| {
                let mut columns = line.split('\t');
                let file = columns.nth(1)?;
                (columns.next()? == "Euclid" && columns.next()? == style).then_some(file)
            })
            .expect("Euclid fixture in font index");
        std::fs::read(dir.join(file)).unwrap()
    }

    fn fixtures() -> Fonts {
        let mut db = Database::new();
        db.load_font_data(fixture("Regular"));
        db.load_font_data(fixture("Bold"));
        Fonts::new(db)
    }

    #[test]
    fn measured_glyphs_keep_the_selected_face_and_outline() {
        let fonts = fixtures();
        let family = r#""Missing", 'Euclid', serif"#;
        let run = fonts.shape(family, "A A", "bold").unwrap();
        let [first, space, last] = &run.glyphs[..] else {
            panic!("expected two letters and a space");
        };
        assert!(!first.commands.is_empty());
        assert!(space.commands.is_empty());
        assert!(Arc::ptr_eq(&first.commands, &last.commands));
        assert!(first.x < space.x && space.x < last.x);
        assert!(run.metrics.ascent > 0.);
        assert_eq!(run.metrics.width, last.x + space.x);
        assert_eq!(last.cluster, 2);
        let regular = fonts.shape(family, "A", "").unwrap();
        assert_ne!(first.face, regular.glyphs[0].face);
        let fallback = fonts.shape("Missing", "A", "bold").unwrap();
        assert_eq!(fallback.glyphs[0].face, first.face);
        assert_eq!(fonts.family_name(first.face), Some("Euclid"));
        fonts
            .with_face_data(first.face, |bytes, index| {
                assert!(bytes == fixture("Bold"));
                let font = FontRef::from_index(bytes, index).unwrap();
                assert_eq!(font.charmap().map('A').unwrap().to_u32(), first.id);
            })
            .unwrap();
    }

    #[test]
    fn embedding_reads_the_font_used_for_layout_after_file_replacement() {
        use std::{fs, io::Write};
        let path = std::env::temp_dir().join(format!("typeset-font-{}.ttf", std::process::id()));
        let original = fixture("Regular");
        fs::File::create_new(&path)
            .unwrap()
            .write_all(&original)
            .unwrap();
        let mut db = Database::new();
        db.load_font_file(&path).unwrap();
        let fonts = Fonts::new(db);
        let run = fonts.shape("Euclid", "A", "").unwrap();
        fs::write(&path, fixture("Bold")).unwrap();
        let matches = fonts.with_face_data(run.glyphs[0].face, |data, _| data == original);
        fs::remove_file(path).unwrap();
        assert_eq!(matches, Some(true));
    }

    #[test]
    fn formula_packs_the_same_shaped_run_it_draws() {
        use crate::render::{layout_with_fonts, EngineSvgOptions};
        use crate::view::Item;
        let fonts = fixtures();
        let opts = EngineSvgOptions::default();
        let expected = fonts.shape("Euclid", "€€", "").unwrap();
        let view = layout_with_fonts(r"x\text{€€}y", &opts, &fonts).unwrap();
        let [Item::Glyph { .. }, Item::Text {
            run: Some(run),
            text,
            size,
            x,
            ..
        }, Item::Glyph { x: after, .. }] = &view.items[..]
        else {
            panic!("expected a shaped run between two math glyphs: {view:?}");
        };
        assert_eq!(text, "€€");
        assert_eq!(run.as_ref(), &expected);
        // TeX rounds the advance to the nearest scaled point.
        assert!((after - x - expected.metrics.width * size).abs() < size / 655360.);
    }

    #[test]
    fn a_missing_character_within_a_label_reports_the_codepoint_and_byte() {
        let fonts = fixtures();
        let error = fonts.shape("Euclid", "A\u{10fffd}B", "").unwrap_err();
        assert!(
            error.contains("U+10FFFD") && error.contains("byte 1"),
            "{error}"
        );
    }

    #[test]
    fn a_composed_accent_keeps_its_source_cluster() {
        let fonts = fixtures();
        let composed = fonts.shape("Euclid", "é", "").unwrap();
        let run = fonts.shape("Euclid", "e\u{301}B", "").unwrap();
        assert_eq!(run.glyphs[0], composed.glyphs[0]);
        assert_eq!(run.glyphs[1].cluster, 3);
    }
}
