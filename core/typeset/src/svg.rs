//! Paint a shipped-out formula as SVG (glyph outlines, rules and, for the characters the TeX fonts lack, text in their
//! system font): the images the app exports, copies and places in Office documents. One TeX "em" (10pt at the
//! formula's size) maps to `px_per_em` pixels; every font is scaled from its TeX size, so the image is the editor's
//! layout exactly. The text is written number for number as the TypeScript engine wrote it. What is drawn is the
//! formula's view (view.rs), which the windows draw too.

use crate::nodes::{BoxNode, Tag};
use crate::shipout::ShipResult;
use crate::view::{outline_source, view_of, Item, ViewOptions};
use serde::Deserialize;
use std::collections::HashMap;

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
    let view = view_of(
        b,
        ship,
        &ViewOptions {
            px_per_em: opts.px_per_em,
            glyphs: opts.glyphs,
            atom_color: opts.atom_color,
            hide_glyph: opts.hide_glyph,
            ovals: &opts.ovals,
            color: opts.color.as_deref(),
        },
    );
    // definitions in the order they are first used (insertion-ordered, as a JavaScript Map)
    let mut defs: Vec<(String, String)> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    for item in &view.items {
        match item {
            Item::Rule {
                x,
                y,
                width,
                height,
                color,
            } => parts.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}/>",
                fmt(*x),
                fmt(*y),
                fmt(*width),
                fmt(*height),
                fill(color.as_deref())
            )),
            Item::Glyph {
                outline,
                x,
                y,
                scale,
                color,
            } => {
                let source = outline_source(*outline);
                if !source.from_table {
                    parts.push(format!(
                        "<path transform=\"translate({} {}) scale({} {})\" d=\"{}\"{}/>",
                        fmt(*x),
                        fmt(*y),
                        fmt(*scale),
                        fmt(-scale),
                        esc(&source.d),
                        fill(color.as_deref())
                    ));
                    continue;
                }
                let id = format!("{prefix}{}-{}", sanitize(&source.font), source.code);
                if !defs.iter().any(|(i, _)| i == &id) {
                    defs.push((id.clone(), source.d.clone()));
                }
                parts.push(format!(
                    "<use xlink:href=\"#{id}\" href=\"#{id}\" transform=\"translate({} {}) scale({} {})\"{}/>",
                    fmt(*x),
                    fmt(*y),
                    fmt(*scale),
                    fmt(-scale),
                    fill(color.as_deref())
                ));
            }
            Item::Text {
                family,
                italic,
                bold,
                text,
                x,
                y,
                size,
                color,
                ..
            } => parts.push(format!(
                "<text x=\"{}\" y=\"{}\" font-family=\"{}\" font-size=\"{}\"{}{}{}>{}</text>",
                fmt(*x),
                fmt(*y),
                esc(family),
                fmt(*size),
                if *italic { " font-style=\"italic\"" } else { "" },
                if *bold { " font-weight=\"bold\"" } else { "" },
                fill(color.as_deref()),
                esc(text)
            )),
            Item::Oval {
                cx,
                cy,
                rx,
                ry,
                stroke,
                color,
            } => parts.push(format!(
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
                fmt(*cx),
                fmt(*cy),
                fmt(*rx),
                fmt(*ry),
                esc(color),
                fmt(*stroke)
            )),
        }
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
        left: view.left,
        right: view.right,
        ascent: view.ascent,
        descent: view.descent,
        missing: view.missing,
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
