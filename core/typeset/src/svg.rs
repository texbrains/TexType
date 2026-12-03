//! Paint a shipped-out formula as SVG (glyph outlines, rules and, for the characters the TeX fonts lack, text in their
//! system font): the images the app exports, copies and places in Office documents. One TeX "em" (10pt at the
//! formula's size) maps to `px_per_em` pixels; every font is scaled from its TeX size, so the image is the editor's
//! layout exactly. The text is written number for number as the TypeScript engine wrote it.

use crate::nodes::{BoxNode, Tag};
use crate::shipout::ShipResult;
use crate::tfm::FontKind;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};

/// Outlines of one TeX font: SVG path data per character code, font units, y up.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlyphTable {
    pub tfm: String,
    pub units_per_em: f64,
    pub glyphs: HashMap<String, GlyphOutline>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum GlyphOutline {
    Path(String),
    Object { d: String },
}

impl GlyphOutline {
    pub fn d(&self) -> &str {
        match self {
            GlyphOutline::Path(d) | GlyphOutline::Object { d } => d,
        }
    }
}

/// Contour ovals over integral signs (box and stroke thickness in sp).
pub struct Oval {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub thickness: i64,
    pub tag: Tag,
}

/// Something drawn over an atom's box (sp, formula coordinates), e.g. a custom symbol's artwork.
pub struct SvgOverlay {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub color: Option<String>,
    /// markup in a box `width` x `height` px whose top-left corner is (0, 0)
    pub markup: Box<dyn Fn(f64, f64) -> String>,
}

pub struct SvgOptions<'a> {
    /// pixels per TeX em (10pt at the formula's size)
    pub px_per_em: f64,
    /// outlines of a TeX font by TFM name; None when not loaded (the font is listed in `missing`)
    pub glyphs: &'a dyn Fn(&str) -> Option<&'a GlyphTable>,
    /// colour of glyphs and rules without one of their own
    pub color: Option<String>,
    pub atom_color: Option<&'a dyn Fn(Tag) -> Option<String>>,
    /// glyphs not to draw
    pub hide_glyph: Option<&'a dyn Fn(Tag) -> bool>,
    pub ovals: Vec<Oval>,
    pub overlays: Vec<SvgOverlay>,
    /// prefix of the ids of glyph definitions (unique when several images share a page)
    pub id_prefix: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SvgFormula {
    /// <defs> and drawing, in px, the formula's reference point (left end of its baseline) at (0, 0)
    pub body: String,
    /// how far the drawing reaches from the reference point, px: left (>= 0), right, above and below the baseline
    pub left: f64,
    pub right: f64,
    pub ascent: f64,
    pub descent: f64,
    /// TeX fonts whose outlines were not available (their glyphs are missing)
    pub missing: Vec<String>,
}

const TEN_PT: f64 = 10.0 * 65536.0;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A number as the TypeScript engine wrote it: rounded to thousandths (halves up), shortest form, no "-0".
pub fn fmt(v: f64) -> String {
    // Math.round(v * 1000) / 1000
    let y = v * 1000.0;
    let f = y.floor();
    let r = (if y - f >= 0.5 { f + 1.0 } else { f }) / 1000.0;
    if r == 0.0 {
        "0".into()
    } else {
        format!("{r}")
    }
}

/// How far the ink of the glyphs and rules reaches past the box (sp): left, right, above, below.
pub fn ink_overflow(
    ship: &ShipResult,
    width: i64,
    height: i64,
    depth: i64,
    hide_glyph: Option<&dyn Fn(Tag) -> bool>,
) -> [i64; 4] {
    let (mut x0, mut x1, mut y0, mut y1) = (0, width, -height, depth);
    for g in &ship.glyphs {
        if hide_glyph.is_some_and(|hide| hide(g.tag)) {
            continue;
        }
        let i = g.font.char_info(g.ch);
        let o = g.font.ink_overhang(g.ch).unwrap_or([0; 4]);
        x0 = x0.min(g.x - o[0]);
        x1 = x1.max(g.x + g.font.char_width(&i) + o[1]);
        y0 = y0.min(g.y - g.font.char_height(&i) - o[2]);
        y1 = y1.max(g.y + g.font.char_depth(&i) + o[3]);
    }
    for r in &ship.rules {
        x0 = x0.min(r.x);
        x1 = x1.max(r.x + r.width);
        y0 = y0.min(r.y);
        y1 = y1.max(r.y + r.height);
    }
    [-x0, x1 - width, -height - y0, y1 - depth]
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn formula_svg_body(b: &BoxNode, ship: &ShipResult, opts: &SvgOptions) -> SvgFormula {
    let k = opts.px_per_em / TEN_PT; // px per sp
    let prefix = opts.id_prefix.as_deref().unwrap_or("vtx-");
    let fill =
        |color: Option<&str>| color.map_or(String::new(), |c| format!(" fill=\"{}\"", esc(c)));
    let atom_color = |tag: Tag| opts.atom_color.and_then(|f| f(tag));
    // definitions in the order they are first used (insertion-ordered, as a JavaScript Map)
    let mut defs: Vec<(String, String)> = Vec::new();
    let mut missing: BTreeMap<usize, String> = BTreeMap::new();
    let mut parts: Vec<String> = Vec::new();
    // rules first: a \colorbox's background is one
    for r in &ship.rules {
        let color = r.color.clone().or_else(|| atom_color(r.tag));
        parts.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}/>",
            fmt(r.x as f64 * k),
            fmt(r.y as f64 * k),
            fmt(r.width as f64 * k),
            fmt(r.height as f64 * k),
            fill(color.as_deref())
        ));
    }
    for g in &ship.glyphs {
        if opts.hide_glyph.is_some_and(|hide| hide(g.tag)) {
            continue;
        }
        let color = atom_color(g.tag);
        let (x, y) = (g.x as f64 * k, g.y as f64 * k);
        match &g.font.kind {
            FontKind::Path(p) => {
                let Some(d) = p.outlines.get(&g.ch) else {
                    continue;
                };
                let s = (g.font.size as f64 * k) / p.units_per_em;
                parts.push(format!(
                    "<path transform=\"translate({} {}) scale({} {})\" d=\"{}\"{}/>",
                    fmt(x),
                    fmt(y),
                    fmt(s),
                    fmt(-s),
                    esc(d),
                    fill(color.as_deref())
                ));
                continue;
            }
            FontKind::Native(n) => {
                let style: Vec<&str> = n.style.split_whitespace().collect();
                let text = char::from_u32(g.ch as u32)
                    .map(|c| c.to_string())
                    .unwrap_or_default();
                parts.push(format!(
                    "<text x=\"{}\" y=\"{}\" font-family=\"{}\" font-size=\"{}\"{}{}{}>{}</text>",
                    fmt(x),
                    fmt(y),
                    esc(&n.family),
                    fmt(g.font.size as f64 * k),
                    if style.contains(&"italic") {
                        " font-style=\"italic\""
                    } else {
                        ""
                    },
                    if style.contains(&"bold") {
                        " font-weight=\"bold\""
                    } else {
                        ""
                    },
                    fill(color.as_deref()),
                    esc(&text)
                ));
                continue;
            }
            FontKind::Tfm => {}
        }
        let Some(table) = (opts.glyphs)(&g.font.name) else {
            if !missing.values().any(|m| m == &g.font.name) {
                missing.insert(missing.len(), g.font.name.clone());
            }
            continue;
        };
        let Some(outline) = table.glyphs.get(&g.ch.to_string()) else {
            continue;
        };
        let id = format!("{prefix}{}-{}", sanitize(&table.tfm), g.ch);
        if !defs.iter().any(|(i, _)| i == &id) {
            defs.push((id.clone(), outline.d().to_string()));
        }
        let s = (g.font.size as f64 * k) / table.units_per_em;
        parts.push(format!(
            "<use xlink:href=\"#{id}\" href=\"#{id}\" transform=\"translate({} {}) scale({} {})\"{}/>",
            fmt(x),
            fmt(y),
            fmt(s),
            fmt(-s),
            fill(color.as_deref())
        ));
    }
    for o in &opts.ovals {
        let color = atom_color(o.tag)
            .or_else(|| opts.color.clone())
            .unwrap_or_else(|| "#000".into());
        parts.push(format!(
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
            fmt(((o.x0 + o.x1) / 2.0) * k),
            fmt(((o.y0 + o.y1) / 2.0) * k),
            fmt(((o.x1 - o.x0) / 2.0) * k),
            fmt(((o.y1 - o.y0) / 2.0) * k),
            esc(&color),
            fmt(o.thickness as f64 * k)
        ));
    }
    for o in &opts.overlays {
        let (w, h) = ((o.x1 - o.x0) as f64 * k, (o.y1 - o.y0) as f64 * k);
        // as the TypeScript `!(w > 0) || !(h > 0)`: no drawing for an empty or undefined size
        if w.is_nan() || h.is_nan() || w <= 0.0 || h <= 0.0 {
            continue;
        }
        parts.push(format!(
            "<g transform=\"translate({} {})\"{}>{}</g>",
            fmt(o.x0 as f64 * k),
            fmt(o.y0 as f64 * k),
            fill(o.color.as_deref()),
            (o.markup)(w, h)
        ));
    }
    let [ink_left, ink_right, ink_top, ink_bottom] =
        ink_overflow(ship, b.width, b.height, b.depth, opts.hide_glyph);
    let defs_xml = if defs.is_empty() {
        String::new()
    } else {
        format!(
            "<defs>{}</defs>",
            defs.iter()
                .map(|(id, d)| format!("<path id=\"{id}\" d=\"{}\"/>", esc(d)))
                .collect::<String>()
        )
    };
    SvgFormula {
        body: format!(
            "{defs_xml}<g fill=\"{}\">{}</g>",
            esc(opts.color.as_deref().unwrap_or("#000")),
            parts.concat()
        ),
        left: ink_left.max(0) as f64 * k,
        right: (b.width + ink_right.max(0)) as f64 * k,
        ascent: (b.height + ink_top.max(0)) as f64 * k,
        descent: (b.depth + ink_bottom.max(0)) as f64 * k,
        missing: missing.into_values().collect(),
    }
}

/// A standalone SVG of the formula with `padding` px around its drawing.
pub fn formula_svg(b: &BoxNode, ship: &ShipResult, opts: &SvgOptions, padding: f64) -> String {
    let f = formula_svg_body(b, ship, opts);
    let w = f.left + f.right + 2.0 * padding;
    let h = f.ascent + f.descent + 2.0 * padding;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\">{}</svg>",
        fmt(w),
        fmt(h),
        fmt(-f.left - padding),
        fmt(-f.ascent - padding),
        fmt(w),
        fmt(h),
        f.body
    )
}
