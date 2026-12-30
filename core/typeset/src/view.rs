//! The formula as a list of things to draw, in px around its reference point (the left end of its baseline, y down):
//! rules, glyph outlines, text in system fonts and contour ovals. The SVG pictures (svg.rs) and the windows (through
//! the app's C interface) draw this one list, so a formula looks the same in both.

use crate::nodes::{BoxNode, Tag};
use crate::shipout::ShipResult;
use crate::svg::{ink_overflow, GlyphTable, Oval};
use crate::tfm::FontKind;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const TEN_PT: f64 = 10.0 * 65536.0;

/// What a view is made from, besides the shipped formula.
pub struct ViewOptions<'a, 'b> {
    /// pixels per TeX em (10pt at the formula's size)
    pub px_per_em: f64,
    /// outlines of a TeX font by TFM name; None when not loaded (the font is listed in `missing`)
    pub glyphs: &'a dyn Fn(&str) -> Option<&'a GlyphTable>,
    pub atom_color: Option<&'a dyn Fn(Tag) -> Option<String>>,
    /// glyphs not to draw
    pub hide_glyph: Option<&'a dyn Fn(Tag) -> bool>,
    pub ovals: &'b [Oval],
    /// colour of an oval whose atom has none
    pub color: Option<&'b str>,
}

/// One formula to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// Logical advance along the baseline, excluding ink overhangs.
    pub advance: f64,
    /// how far the drawing reaches from the reference point, px: left (>= 0), right, above and below the baseline
    pub left: f64,
    pub right: f64,
    pub ascent: f64,
    pub descent: f64,
    /// in drawing order: rules first (a \colorbox's background is one), then glyphs, then ovals
    pub items: Vec<Item>,
    /// TeX fonts whose outlines were not available (their glyphs are missing)
    pub missing: Vec<String>,
}

/// A colour as the formula gives it (a CSS colour); None: the formula's colour.
pub type Colour = Option<String>;

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// a filled rectangle, top-left corner at (x, y)
    Rule {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        color: Colour,
    },
    /// a glyph's outline (`outline_commands`), its origin at (x, y), font units times `scale` (y up in the outline)
    Glyph {
        outline: OutlineId,
        x: f64,
        y: f64,
        scale: f64,
        color: Colour,
    },
    /// System text at baseline origin (x, y). A shaped run uses em coordinates relative to this point.
    Text {
        run: Option<Arc<crate::fonts::Run>>,
        family: String,
        italic: bool,
        bold: bool,
        text: String,
        x: f64,
        y: f64,
        size: f64,
        color: Colour,
    },
    /// a contour oval over an integral sign: centre, radii, stroke width
    Oval {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        stroke: f64,
        color: String,
    },
}

/// An outline, the same for every formula drawn in this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OutlineId(pub u32);

/// Where an outline comes from: a TeX font's outline table (drawn once in a picture's <defs>) or an outline font's
/// own glyph (drawn in place).
#[derive(Debug, Clone)]
pub struct OutlineSource {
    /// the TFM name of the table, or the outline font's name
    pub font: String,
    pub code: i64,
    pub from_table: bool,
    /// SVG path data, font units, y up
    pub d: String,
}

/// One step of an outline, absolute font units (y up): move, line, cubic or quadratic curve (control points first),
/// close.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCommand {
    Move(f64, f64),
    Line(f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Quad(f64, f64, f64, f64),
    Close,
}

#[derive(Default)]
struct Registry {
    ids: HashMap<(String, i64, bool), OutlineId>,
    sources: Vec<Arc<OutlineSource>>,
    commands: HashMap<OutlineId, Arc<[PathCommand]>>,
}

fn registry() -> &'static Mutex<Registry> {
    static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
    REGISTRY.get_or_init(Mutex::default)
}

fn intern(font: &str, code: i64, from_table: bool, d: &str) -> OutlineId {
    let mut r = registry()
        .lock()
        .expect("the outline registry is not poisoned");
    if let Some(&id) = r.ids.get(&(font.to_string(), code, from_table)) {
        return id;
    }
    let id = OutlineId(r.sources.len() as u32);
    r.sources.push(Arc::new(OutlineSource {
        font: font.to_string(),
        code,
        from_table,
        d: d.to_string(),
    }));
    r.ids.insert((font.to_string(), code, from_table), id);
    id
}

/// Where the outline `id` comes from.
pub fn outline_source(id: OutlineId) -> Arc<OutlineSource> {
    registry()
        .lock()
        .expect("the outline registry is not poisoned")
        .sources[id.0 as usize]
        .clone()
}

/// The outline `id` as path commands (read once).
pub fn outline_commands(id: OutlineId) -> Result<Arc<[PathCommand]>, String> {
    if let Some(found) = registry()
        .lock()
        .expect("the outline registry is not poisoned")
        .commands
        .get(&id)
    {
        return Ok(found.clone());
    }
    let source = outline_source(id);
    let commands: Arc<[PathCommand]> = parse_path(&source.d)
        .map_err(|e| format!("the outline of {} {}: {e}", source.font, source.code))?
        .into();
    registry()
        .lock()
        .expect("the outline registry is not poisoned")
        .commands
        .insert(id, commands.clone());
    Ok(commands)
}

/// SVG path data -> absolute commands. The outlines use M, L, H, V, C, Q and Z (either case).
pub fn parse_path(d: &str) -> Result<Vec<PathCommand>, String> {
    let bytes = d.as_bytes();
    let mut at = 0;
    let mut out = Vec::new();
    let (mut x, mut y, mut start) = (0.0f64, 0.0f64, (0.0f64, 0.0f64));
    let mut verb = b'M';
    let skip = |at: &mut usize| {
        while *at < bytes.len() && (bytes[*at].is_ascii_whitespace() || bytes[*at] == b',') {
            *at += 1;
        }
    };
    let number = |at: &mut usize| -> Result<f64, String> {
        skip(at);
        let begin = *at;
        if *at < bytes.len() && (bytes[*at] == b'-' || bytes[*at] == b'+') {
            *at += 1;
        }
        let mut seen_dot = false;
        let mut seen_e = false;
        while *at < bytes.len() {
            let c = bytes[*at];
            if c.is_ascii_digit() {
                *at += 1;
            } else if c == b'.' && !seen_dot && !seen_e {
                seen_dot = true;
                *at += 1;
            } else if (c == b'e' || c == b'E') && !seen_e {
                seen_e = true;
                *at += 1;
                if *at < bytes.len() && (bytes[*at] == b'-' || bytes[*at] == b'+') {
                    *at += 1;
                }
            } else {
                break;
            }
        }
        d[begin..*at]
            .parse::<f64>()
            .map_err(|_| format!("no number at {begin}"))
    };
    loop {
        skip(&mut at);
        if at >= bytes.len() {
            break;
        }
        if bytes[at].is_ascii_alphabetic() {
            verb = bytes[at];
            at += 1;
        } else if verb == b'Z' || verb == b'z' {
            return Err(format!("a number after Z at {at}"));
        }
        let relative = verb.is_ascii_lowercase();
        let (ox, oy) = if relative { (x, y) } else { (0.0, 0.0) };
        match verb.to_ascii_uppercase() {
            b'M' => {
                x = ox + number(&mut at)?;
                y = oy + number(&mut at)?;
                start = (x, y);
                out.push(PathCommand::Move(x, y));
                // further pairs after a move are lines
                verb = if relative { b'l' } else { b'L' };
            }
            b'L' => {
                x = ox + number(&mut at)?;
                y = oy + number(&mut at)?;
                out.push(PathCommand::Line(x, y));
            }
            b'H' => {
                x = ox + number(&mut at)?;
                out.push(PathCommand::Line(x, y));
            }
            b'V' => {
                y = oy + number(&mut at)?;
                out.push(PathCommand::Line(x, y));
            }
            b'C' => {
                let (x1, y1) = (ox + number(&mut at)?, oy + number(&mut at)?);
                let (x2, y2) = (ox + number(&mut at)?, oy + number(&mut at)?);
                x = ox + number(&mut at)?;
                y = oy + number(&mut at)?;
                out.push(PathCommand::Cubic(x1, y1, x2, y2, x, y));
            }
            b'Q' => {
                let (x1, y1) = (ox + number(&mut at)?, oy + number(&mut at)?);
                x = ox + number(&mut at)?;
                y = oy + number(&mut at)?;
                out.push(PathCommand::Quad(x1, y1, x, y));
            }
            b'Z' => {
                (x, y) = start;
                out.push(PathCommand::Close);
            }
            other => return Err(format!("the command {} is not read", other as char)),
        }
    }
    Ok(out)
}

/// The view of a shipped-out formula.
pub fn view_of(b: &BoxNode, ship: &ShipResult, opts: &ViewOptions) -> View {
    let k = opts.px_per_em / TEN_PT; // px per sp
    let atom_color = |tag: Tag| opts.atom_color.and_then(|f| f(tag));
    let mut items = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for r in &ship.rules {
        items.push(Item::Rule {
            x: r.x as f64 * k,
            y: r.y as f64 * k,
            width: r.width as f64 * k,
            height: r.height as f64 * k,
            color: r.color.clone().or_else(|| atom_color(r.tag)),
        });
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
                items.push(Item::Glyph {
                    outline: intern(&g.font.name, g.ch, false, d),
                    x,
                    y,
                    scale: (g.font.size as f64 * k) / p.units_per_em,
                    color,
                });
            }
            FontKind::Native(n) => {
                let style: Vec<&str> = n.style.split_whitespace().collect();
                items.push(Item::Text {
                    run: n.shaped.as_ref().map(|(_, run)| run.clone()),
                    family: n.family.clone(),
                    italic: style.contains(&"italic"),
                    bold: style.contains(&"bold"),
                    text: n.shaped.as_ref().map_or_else(
                        || {
                            char::from_u32(g.ch as u32)
                                .expect("measured native character")
                                .to_string()
                        },
                        |(text, _)| text.clone(),
                    ),
                    x,
                    y,
                    size: g.font.size as f64 * k,
                    color,
                });
            }
            FontKind::Tfm => {
                let Some(table) = (opts.glyphs)(&g.font.name) else {
                    if !missing.contains(&g.font.name) {
                        missing.push(g.font.name.clone());
                    }
                    continue;
                };
                let Some(outline) = table.glyphs.get(&g.ch.to_string()) else {
                    continue;
                };
                items.push(Item::Glyph {
                    outline: intern(&table.tfm, g.ch, true, outline.d()),
                    x,
                    y,
                    scale: (g.font.size as f64 * k) / table.units_per_em,
                    color,
                });
            }
        }
    }
    for o in opts.ovals {
        items.push(Item::Oval {
            cx: ((o.x0 + o.x1) / 2.0) * k,
            cy: ((o.y0 + o.y1) / 2.0) * k,
            rx: ((o.x1 - o.x0) / 2.0) * k,
            ry: ((o.y1 - o.y0) / 2.0) * k,
            stroke: o.thickness as f64 * k,
            color: atom_color(o.tag)
                .or_else(|| opts.color.map(str::to_string))
                .unwrap_or_else(|| "#000".into()),
        });
    }
    let [ink_left, ink_right, ink_top, ink_bottom] =
        ink_overflow(ship, b.width, b.height, b.depth, opts.hide_glyph);
    View {
        advance: b.width as f64 * k,
        left: ink_left.max(0) as f64 * k,
        right: (b.width + ink_right.max(0)) as f64 * k,
        ascent: (b.height + ink_top.max(0)) as f64 * k,
        descent: (b.depth + ink_bottom.max(0)) as f64 * k,
        items,
        missing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_read_absolute_and_relative() {
        let c = parse_path("M10 20H30V40L50 60C1 2 3 4 5 6Zm1 1l2 2q1 1 2 2z").expect("reads");
        assert_eq!(c[0], PathCommand::Move(10.0, 20.0));
        assert_eq!(c[1], PathCommand::Line(30.0, 20.0));
        assert_eq!(c[2], PathCommand::Line(30.0, 40.0));
        assert_eq!(c[5], PathCommand::Close);
        // after Z the current point is the subpath's start (10, 20)
        assert_eq!(c[6], PathCommand::Move(11.0, 21.0));
        assert_eq!(c[7], PathCommand::Line(13.0, 23.0));
        assert_eq!(c[8], PathCommand::Quad(14.0, 24.0, 15.0, 25.0));
        assert!(parse_path("M1 2A1 1 0 0 0 3 3").is_err());
    }
}
