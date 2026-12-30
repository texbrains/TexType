//! TeX font metric data (tex.web part 30) for a font loaded at a given size, and the two fonts that are not TFM fonts:
//! a system font measured by the host (Chinese in \text, the editor's letter font) and glyphs drawn from outlines
//! (the rare integrals, \mathbbm). All three answer TeX's questions (char_info, widths, parameters) the same way.

use crate::arith::{div, js_round, store_scaled};
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Raw TFM data as produced by tools/tfm2json.py (fix_words kept raw).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TfmData {
    pub name: String,
    #[serde(default)]
    pub checksum: i64,
    pub design_size: i64,
    #[serde(default)]
    pub coding_scheme: String,
    pub bc: i64,
    pub ec: i64,
    pub widths: Vec<i64>,
    pub heights: Vec<i64>,
    pub depths: Vec<i64>,
    pub italics: Vec<i64>,
    pub chars: HashMap<String, [i64; 6]>,
    pub lig_kern: Vec<[i64; 4]>,
    pub kerns: Vec<i64>,
    pub exten: Vec<[i64; 4]>,
    pub params: Vec<i64>,
    /// Not TFM data: how far a character's outline reaches past its box, left of 0, right of its width, above its
    /// height, below its depth (thousandths of the design size); only characters where it matters.
    #[serde(default)]
    pub ink: HashMap<String, [i64; 4]>,
}

pub const NO_TAG: i64 = 0;
pub const LIG_TAG: i64 = 1;
pub const LIST_TAG: i64 = 2;
pub const EXT_TAG: i64 = 3;
pub const STOP_FLAG: i64 = 128;
pub const KERN_FLAG: i64 = 128;

/// char_info four_quarters for one character (or the null character).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CharInfo {
    pub exists: bool,
    pub wi: usize,
    pub hi: usize,
    pub di: usize,
    pub ii: usize,
    pub tag: i64,
    pub rem: i64,
}

pub const NULL_CHARACTER: CharInfo = CharInfo {
    exists: false,
    wi: 0,
    hi: 0,
    di: 0,
    ii: 0,
    tag: 0,
    rem: 0,
};

/// A lig/kern instruction (skip_byte, next_char, op_byte, rem_byte).
#[derive(Debug, Clone, Copy)]
pub struct LigKern {
    pub skip: i64,
    pub next: i64,
    pub op: i64,
    pub rem: i64,
}

/// Ink box of one character of a system font at 1em: advance width, ascent, descent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NativeMetrics {
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    /// how far the ink reaches right of the advance (a slanted letter), used as its italic correction
    pub italic: f64,
    /// how far the ink reaches left of the origin (the tail of an italic f)
    pub left: f64,
}

/// Measures text at 1em in a font: family list, the text, style words ("italic", "bold", "italic bold" or "").
pub type NativeMeasure = Rc<dyn Fn(&str, &str, &str) -> Option<NativeMetrics>>;

/// A system font: metrics measured on demand by the host.
pub struct NativeFont {
    /// A run shaped as a unit before TeX packs it. The editor instead measures individual characters.
    pub(crate) shaped: Option<(String, std::sync::Arc<crate::fonts::Run>)>,
    pub family: String,
    /// style words ("" for the regular face)
    pub style: String,
    covers: Option<Rc<dyn Fn(u32) -> bool>>,
    measure: NativeMeasure,
    cache: RefCell<HashMap<i64, CharInfo>>,
    /// widths, heights, depths, italic corrections, left overhangs, by measured index
    metrics: RefCell<Vec<[i64; 5]>>,
    measured_space: Cell<Option<i64>>,
}

/// Glyphs drawn from outline data (font units, y up), by character code.
pub struct PathFont {
    pub units_per_em: f64,
    pub outlines: HashMap<i64, String>,
    /// character code of each command's text-size glyph (rare integrals only)
    pub codes: HashMap<String, i64>,
    infos: HashMap<i64, CharInfo>,
    metrics: HashMap<i64, [i64; 4]>,
}

pub enum FontKind {
    Tfm,
    Native(NativeFont),
    Path(PathFont),
}

static FONT_SERIAL: AtomicU32 = AtomicU32::new(0);

/// An internal font: one TFM file loaded at one size (TeX's internal_font_number), or a system or outline font.
pub struct TexFont {
    pub id: u32,
    pub name: String,
    /// sp
    pub size: i64,
    pub design_size: i64,
    pub bc: i64,
    pub ec: i64,
    widths: Vec<i64>,
    heights: Vec<i64>,
    depths: Vec<i64>,
    italics: Vec<i64>,
    pub kerns: Vec<i64>,
    /// params[1..n]; params[1] = slant (scaled number)
    pub params: Vec<i64>,
    pub lig_kern: Vec<LigKern>,
    pub exten: Vec<[i64; 4]>,
    pub skew_char: i64,
    info: HashMap<i64, CharInfo>,
    ink: HashMap<i64, [i64; 4]>,
    pub kind: FontKind,
}

impl std::fmt::Debug for TexFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}@{}", self.name, self.size)
    }
}

fn empty_tfm(name: String) -> TfmData {
    TfmData {
        name,
        checksum: 0,
        design_size: 10 << 20,
        coding_scheme: String::new(),
        bc: 0,
        ec: 0,
        widths: vec![0],
        heights: vec![0],
        depths: vec![0],
        italics: vec![0],
        chars: HashMap::new(),
        lig_kern: Vec::new(),
        kerns: Vec::new(),
        exten: Vec::new(),
        params: vec![0; 7],
        ink: HashMap::new(),
    }
}

impl TexFont {
    /// Font `data` at `size` sp (None = its design size).
    pub fn new(data: &TfmData, size: Option<i64>) -> TexFont {
        // The design size is stored as fix_word points; TeX converts it to sp by shifting (tex.web 568).
        let design_size = div(data.design_size, 16);
        let size = size.unwrap_or(design_size);
        let z = size;
        let scale = |v: &Vec<i64>| v.iter().map(|&fw| store_scaled(fw, z)).collect::<Vec<_>>();
        let mut params = vec![0];
        for (k, &fw) in data.params.iter().enumerate() {
            params.push(if k == 0 { fw >> 4 } else { store_scaled(fw, z) }); // slant: a pure number (tex.web 575)
        }
        while params.len() <= 7 {
            params.push(0); // at least 7 params (tex.web 576)
        }
        let info = data
            .chars
            .iter()
            .map(|(code, &[wi, hi, di, ii, tag, rem])| {
                let i = CharInfo {
                    exists: wi > 0,
                    wi: wi as usize,
                    hi: hi as usize,
                    di: di as usize,
                    ii: ii as usize,
                    tag,
                    rem,
                };
                (code.parse::<i64>().unwrap_or(-1), i)
            })
            .collect();
        TexFont {
            id: FONT_SERIAL.fetch_add(1, Ordering::Relaxed) + 1,
            name: data.name.clone(),
            size,
            design_size,
            bc: data.bc,
            ec: data.ec,
            widths: scale(&data.widths),
            heights: scale(&data.heights),
            depths: scale(&data.depths),
            italics: scale(&data.italics),
            kerns: scale(&data.kerns),
            params,
            lig_kern: data
                .lig_kern
                .iter()
                .map(|&[skip, next, op, rem]| LigKern {
                    skip,
                    next,
                    op,
                    rem,
                })
                .collect(),
            exten: data.exten.clone(),
            skew_char: -1,
            info,
            ink: data
                .ink
                .iter()
                .filter_map(|(c, v)| c.parse::<i64>().ok().map(|c| (c, *v)))
                .collect(),
            kind: FontKind::Tfm,
        }
    }

    /// A system font at `size` sp, measured by `measure`.
    pub fn native(
        family: &str,
        size: i64,
        measure: NativeMeasure,
        style: &str,
        covers: Option<Rc<dyn Fn(u32) -> bool>>,
    ) -> TexFont {
        let name = format!(
            "native:{family}{}",
            if style.is_empty() {
                String::new()
            } else {
                format!(":{style}")
            }
        );
        let mut f = TexFont::new(
            &TfmData {
                ec: 0x10ffff,
                ..empty_tfm(name)
            },
            Some(size),
        );
        f.kind = FontKind::Native(NativeFont {
            shaped: None,
            family: family.to_string(),
            style: style.to_string(),
            covers,
            measure,
            cache: RefCell::new(HashMap::new()),
            metrics: RefCell::new(vec![[0; 5]]),
            measured_space: Cell::new(None),
        });
        f
    }

    /// One unbreakable run with one TeX advance. Shipout keeps the original glyph positions.
    pub(crate) fn shaped(
        family: &str,
        size: i64,
        text: String,
        run: crate::fonts::Run,
        style: &str,
    ) -> Font {
        let metrics = run.metrics;
        let mut font = Self::native(
            family,
            size,
            Rc::new(move |_, _, _| Some(metrics)),
            style,
            None,
        );
        let FontKind::Native(native) = &mut font.kind else {
            unreachable!()
        };
        native.shaped = Some((text, std::sync::Arc::new(run)));
        Rc::new(font)
    }

    /// Outline glyphs at `size` sp: `glyphs` are (code, outline, advance, height, depth, italic, list successor) in
    /// font units.
    pub fn paths(
        name: &str,
        units_per_em: f64,
        size: i64,
        glyphs: &[PathGlyphSpec],
        codes: HashMap<String, i64>,
    ) -> TexFont {
        let mut f = TexFont::new(&empty_tfm(format!("paths:{name}")), Some(size));
        let scaled = |v: f64| js_round(v / units_per_em * size as f64);
        let mut font = PathFont {
            units_per_em,
            outlines: HashMap::new(),
            codes,
            infos: HashMap::new(),
            metrics: HashMap::new(),
        };
        for g in glyphs {
            font.outlines.insert(g.code, g.path.clone());
            font.metrics.insert(
                g.code,
                [
                    scaled(g.advance),
                    scaled(g.height),
                    scaled(g.depth),
                    scaled(g.italic),
                ],
            );
            let u = g.code as usize;
            let (tag, rem) = match g.larger {
                Some(next) => (LIST_TAG, next),
                None => (0, 0),
            };
            font.infos.insert(
                g.code,
                CharInfo {
                    exists: true,
                    wi: u,
                    hi: u,
                    di: u,
                    ii: u,
                    tag,
                    rem,
                },
            );
        }
        f.kind = FontKind::Path(font);
        f
    }

    pub fn is_native(&self) -> bool {
        matches!(self.kind, FontKind::Native(_))
    }

    pub fn is_path(&self) -> bool {
        matches!(self.kind, FontKind::Path(_))
    }

    /// How far a character's ink reaches past its box (sp at this size): left of its origin, right of its width,
    /// above its height, below its depth; None when it stays inside.
    pub fn ink_overhang(&self, c: i64) -> Option<[i64; 4]> {
        if let FontKind::Native(n) = &self.kind {
            let i = self.char_info(c);
            if !i.exists {
                return None;
            }
            let m = n.metrics.borrow()[i.ii];
            let (left, right) = (m[4], m[3]);
            return if left != 0 || right != 0 {
                Some([left, right, 0, 0])
            } else {
                None
            };
        }
        let v = self.ink.get(&c)?;
        let sp = |thousandths: i64| ((thousandths * self.size) as f64 / 1000.0).ceil() as i64;
        Some([sp(v[0]), sp(v[1]), sp(v[2]), sp(v[3])])
    }

    pub fn char_info(&self, c: i64) -> CharInfo {
        match &self.kind {
            FontKind::Tfm => {
                if c < self.bc || c > self.ec {
                    return NULL_CHARACTER;
                }
                self.info.get(&c).copied().unwrap_or(NULL_CHARACTER)
            }
            FontKind::Path(p) => p.infos.get(&c).copied().unwrap_or(NULL_CHARACTER),
            FontKind::Native(n) => {
                if let Some(i) = n.cache.borrow().get(&c) {
                    return *i;
                }
                let covered = n.covers.as_ref().is_none_or(|covers| covers(c as u32));
                let measured = if covered {
                    char::from_u32(c as u32)
                        .and_then(|ch| (n.measure)(&n.family, &ch.to_string(), &n.style))
                } else {
                    None
                };
                let Some(m) = measured else {
                    n.cache.borrow_mut().insert(c, NULL_CHARACTER);
                    return NULL_CHARACTER;
                };
                let size = self.size as f64;
                let mut metrics = n.metrics.borrow_mut();
                let k = metrics.len();
                metrics.push([
                    js_round(m.width * size),
                    js_round(m.ascent * size),
                    js_round(m.descent * size),
                    js_round(m.italic.max(0.0) * size),
                    js_round(m.left.max(0.0) * size),
                ]);
                let i = CharInfo {
                    exists: true,
                    wi: k,
                    hi: k,
                    di: k,
                    ii: k,
                    tag: 0,
                    rem: 0,
                };
                n.cache.borrow_mut().insert(c, i);
                i
            }
        }
    }

    pub fn char_width(&self, i: &CharInfo) -> i64 {
        match &self.kind {
            FontKind::Tfm => self.widths.get(i.wi).copied().unwrap_or(0),
            FontKind::Path(p) => p.metrics.get(&(i.wi as i64)).map_or(0, |m| m[0]),
            FontKind::Native(n) => n.metrics.borrow().get(i.wi).map_or(0, |m| m[0]),
        }
    }

    pub fn char_height(&self, i: &CharInfo) -> i64 {
        match &self.kind {
            FontKind::Tfm => self.heights.get(i.hi).copied().unwrap_or(0),
            FontKind::Path(p) => p.metrics.get(&(i.hi as i64)).map_or(0, |m| m[1]),
            FontKind::Native(n) => n.metrics.borrow().get(i.hi).map_or(0, |m| m[1]),
        }
    }

    pub fn char_depth(&self, i: &CharInfo) -> i64 {
        match &self.kind {
            FontKind::Tfm => self.depths.get(i.di).copied().unwrap_or(0),
            FontKind::Path(p) => p.metrics.get(&(i.di as i64)).map_or(0, |m| m[2]),
            FontKind::Native(n) => n.metrics.borrow().get(i.di).map_or(0, |m| m[2]),
        }
    }

    pub fn char_italic(&self, i: &CharInfo) -> i64 {
        match &self.kind {
            FontKind::Tfm => self.italics.get(i.ii).copied().unwrap_or(0),
            FontKind::Path(p) => p.metrics.get(&(i.ii as i64)).map_or(0, |m| m[3]),
            FontKind::Native(n) => n.metrics.borrow().get(i.ii).map_or(0, |m| m[3]),
        }
    }

    /// Index of the first lig/kern instruction for a character with LIG_TAG.
    pub fn lig_kern_start(&self, i: &CharInfo) -> usize {
        i.rem as usize
    }

    /// tex.web 557: restart address when the first instruction has skip > 128.
    pub fn lig_kern_restart(&self, k: &LigKern) -> usize {
        (256 * k.op + k.rem) as usize
    }

    /// tex.web 557: char_kern for a kern instruction.
    pub fn char_kern(&self, k: &LigKern) -> i64 {
        self.kerns
            .get((256 * (k.op - KERN_FLAG) + k.rem) as usize)
            .copied()
            .unwrap_or(0)
    }

    pub fn param(&self, k: i64) -> i64 {
        if let FontKind::Native(n) = &self.kind {
            // TeX's spacing parameters from the measured space: 2 space, 3 stretch (1/2 of it), 4 shrink (1/3),
            // 5 x-height, 6 quad, 7 extra space (1/3).
            if k == 5 {
                let x = self.char_info(0x78);
                return if x.exists { self.char_height(&x) } else { 0 };
            }
            if k == 6 {
                return self.size;
            }
            if !(2..=7).contains(&k) {
                return 0;
            }
            let space = match n.measured_space.get() {
                Some(s) => s,
                None => {
                    let w = (n.measure)(&n.family, " ", &n.style).map_or(0.25, |m| m.width);
                    let s = js_round(w * self.size as f64);
                    n.measured_space.set(Some(s));
                    s
                }
            };
            return match k {
                2 => space,
                3 => js_round(space as f64 / 2.0),
                _ => js_round(space as f64 / 3.0),
            };
        }
        usize::try_from(k)
            .ok()
            .and_then(|k| self.params.get(k))
            .copied()
            .unwrap_or(0)
    }

    pub fn slant(&self) -> i64 {
        self.param(1)
    }

    pub fn space(&self) -> i64 {
        self.param(2)
    }

    pub fn x_height(&self) -> i64 {
        self.param(5)
    }

    pub fn quad(&self) -> i64 {
        self.param(6)
    }

    /// The outline of a character of an outline font.
    pub fn outline(&self, c: i64) -> Option<&str> {
        match &self.kind {
            FontKind::Path(p) => p.outlines.get(&c).map(String::as_str),
            _ => None,
        }
    }
}

/// One glyph of an outline font (font units, y up).
pub struct PathGlyphSpec {
    pub code: i64,
    pub path: String,
    pub advance: f64,
    pub height: f64,
    pub depth: f64,
    pub italic: f64,
    /// the larger glyph TeX's make_op switches to in display style
    pub larger: Option<i64>,
}

pub type Font = Rc<TexFont>;
