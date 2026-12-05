//! Pointer (ui/kernel/EDITING.md §5, §6.9): the caret stop a click means, and the item a double click selects.
//!
//! Clicks follow AxMath's rule (research: claude-work/axmath-mouse-reverse, selection-caret.md §2): rectangles, not a
//! nearest-point search. Each atom is a rectangle in device pixels: across, its advance, from the caret before it to
//! the caret after it, grown 1 px right and 1 px left (3 px at the start of a slot); up and down, its own box grown by
//! a fraction of the font size, at the top level of the formula the whole row. The point is tested along a slot's
//! atoms (where two rectangles meet, the first one's); in an atom, its slots are tried first, in their order; when no
//! slot holds the point, the middle of the atom's own box decides: the caret after the atom or before it. The start of
//! a slot (an empty slot: its marker) holds the caret at that start. Nothing in the row: the formula's start or end.
//! Pixels are truncated as Windows does; rectangles hold their left and top edges but not their right and bottom.

use crate::model::Model;
use crate::stops::allowed_stops;
use crate::structures::{
    is_placeholder, left_sibling, right_sibling, siblings, slot_atoms, slot_items, slot_order,
    FractionOrder, Slot,
};
use typeset::geometry::{EditorGeometry, Rect};
use typeset::parse::{AtomId, AtomType, BranchName};

/// How far an atom's rectangle reaches above and below its box, in em of the formula's font (AxMath reads it from its
/// style profile; the value is not in the program, so this one is a choice).
pub const HIT_VERTICAL_MARGIN_EM: f64 = 0.2;
/// A double click this close to an empty-slot marker (in em of the slot's size) means its slot.
const MARKER_REACH: f64 = 0.15;
/// The marker's height in em, the caret bar's: converts its size to the slot's em.
const MARKER_EM: f64 = 0.76;

/// A point of the formula: sp, x from its left edge, y down from its baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormulaPoint {
    pub x: f64,
    pub y: f64,
}

/// Where a formula is drawn: page (logical) pixels of its reference point and per sp, the row it stands in, the
/// device pixels per logical pixel and the formula's font size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub left: f64,
    pub baseline_top: f64,
    pub px_per_sp: f64,
    pub band_top: f64,
    pub band_bottom: f64,
    pub scale: f64,
    pub font_px: f64,
}

impl Frame {
    fn page_of(&self, b: Rect) -> Rect {
        Rect {
            x0: self.left + b.x0 * self.px_per_sp,
            x1: self.left + b.x1 * self.px_per_sp,
            y0: self.baseline_top + b.y0 * self.px_per_sp,
            y1: self.baseline_top + b.y1 * self.px_per_sp,
        }
    }

    /// A page point as a formula point.
    pub fn to_formula(&self, x: f64, y: f64) -> FormulaPoint {
        FormulaPoint {
            x: (x - self.left) / self.px_per_sp,
            y: (y - self.baseline_top) / self.px_per_sp,
        }
    }
}

/// Device pixels: left and top included, right and bottom excluded (PtInRect).
#[derive(Debug, Clone, Copy)]
struct PixelRect {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

impl PixelRect {
    fn contains(&self, x: i64, y: i64) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

fn trunc(v: f64) -> i64 {
    v.trunc() as i64
}

fn region(geometry: &EditorGeometry, atom: AtomId) -> Option<Rect> {
    geometry.regions.get(atom.0).map(|r| Rect {
        x0: r.x0,
        y0: r.y0,
        x1: r.x1,
        y1: r.y1,
    })
}

/// An atom's box for hit testing: it ends where its scripts (a subsup right after it) begin, also where TeX boxed
/// them with it (an accented letter).
pub fn region_of(model: &Model, geometry: &EditorGeometry, atom: AtomId) -> Option<Rect> {
    let r = region(geometry, atom)?;
    let scripts = right_sibling(&model.tree, atom)
        .filter(|&n| model.tree.is(n, AtomType::Subsup))
        .and_then(|n| region(geometry, n));
    Some(match scripts {
        Some(s) if s.x0 < r.x1 => Rect {
            x1: r.x0.max(s.x0),
            ..r
        },
        _ => r,
    })
}

fn order(atom: AtomId, model: &Model) -> Vec<typeset::parse::Branch> {
    slot_order(&model.tree, atom, FractionOrder::NumeratorDenominator)
}

// ---------------------------------------------------------------- clicks --

/// The box of a slot's start: the empty slot's marker, else the caret's band at that start.
fn start_box(model: &Model, geometry: &EditorGeometry, first: AtomId) -> Option<Rect> {
    let items: Vec<AtomId> = siblings(&model.tree, first)
        .iter()
        .copied()
        .filter(|&a| !model.tree.is(a, AtomType::First))
        .collect();
    if items.len() == 1 && is_placeholder(&model.tree, items[0]) {
        if let Some(m) = geometry.markers.get(&items[0]) {
            return Some(*m);
        }
    }
    let stop = geometry.stops.get(model.offset_of(first)?)?.as_ref()?;
    Some(Rect {
        x0: stop.x,
        x1: stop.x,
        y0: stop.top,
        y1: stop.bottom,
    })
}

/// An atom's own box (a placeholder among other items: its marker).
fn box_of(model: &Model, geometry: &EditorGeometry, atom: AtomId) -> Option<Rect> {
    region_of(model, geometry, atom).or_else(|| {
        is_placeholder(&model.tree, atom)
            .then(|| geometry.markers.get(&atom).copied())
            .flatten()
    })
}

/// An atom's box across its advance, as tall as its own box: from the caret before it (or its ink, where that begins
/// further left) to the caret after it, but not past where the next item's ink begins.
fn advance_box(model: &Model, geometry: &EditorGeometry, atom: AtomId) -> Option<Rect> {
    let own = box_of(model, geometry, atom)?;
    let stop = |a: AtomId| geometry.stops.get(model.offset_of(a)?)?.as_ref();
    let after = stop(atom);
    let before = left_sibling(&model.tree, atom).and_then(stop);
    // (the caret before the atom, when it is on the atom's line: one line here)
    let next = right_sibling(&model.tree, atom).and_then(|n| box_of(model, geometry, n));
    let x0 = before.map_or(own.x0, |b| own.x0.min(b.x));
    let mut x1 = after.map_or(own.x1, |a| a.x);
    if let Some(n) = next {
        if n.x0 > x0 && n.x0 < x1 {
            x1 = n.x0;
        }
    }
    Some(Rect {
        x0,
        x1,
        y0: own.y0,
        y1: own.y1,
    })
}

fn hit_rect(
    model: &Model,
    geometry: &EditorGeometry,
    frame: &Frame,
    atom: AtomId,
) -> Option<PixelRect> {
    let start = model.tree.is(atom, AtomType::First);
    let b = if start {
        start_box(model, geometry, atom)
    } else {
        advance_box(model, geometry, atom)
    }?;
    let page = frame.page_of(b);
    let s = frame.scale;
    let margin = trunc(HIT_VERTICAL_MARGIN_EM * frame.font_px * s);
    let top_level = model.tree.atom(atom).parent == Some(model.root);
    let (top, bottom) = if top_level {
        (frame.band_top, frame.band_bottom)
    } else {
        (page.y0, page.y1)
    };
    Some(PixelRect {
        left: trunc(page.x0 * s) - trunc(if start { 3.0 * s } else { s }),
        right: trunc(page.x1 * s) + trunc(s),
        top: trunc(top * s) - margin,
        bottom: trunc(bottom * s) + margin,
    })
}

/// Where a click on an atom turns from the caret before it to the caret after it: the middle of the atom's own box.
fn middle_of(
    model: &Model,
    geometry: &EditorGeometry,
    frame: &Frame,
    atom: AtomId,
    rect: PixelRect,
) -> i64 {
    match box_of(model, geometry, atom).map(|b| frame.page_of(b)) {
        Some(p) if p.x1 > p.x0 => trunc((p.x0 + p.x1) / 2.0 * frame.scale),
        _ => trunc((rect.left + rect.right) as f64 / 2.0),
    }
}

/// The atom the caret goes after (a slot's "first": the slot's start) along a slot's atoms, or None when no atom's
/// rectangle holds the point.
fn hit_slot(
    model: &Model,
    geometry: &EditorGeometry,
    frame: &Frame,
    atoms: &[AtomId],
    x: i64,
    y: i64,
) -> Option<AtomId> {
    let empty = atoms.len() == 2 && is_placeholder(&model.tree, atoms[1]);
    for (i, &atom) in atoms.iter().enumerate() {
        // an empty slot is its start, whose rectangle is the marker
        if empty && i == 1 {
            continue;
        }
        let Some(rect) = hit_rect(model, geometry, frame, atom) else {
            continue;
        };
        if !rect.contains(x, y) {
            continue;
        }
        if model.tree.is(atom, AtomType::First) {
            return Some(atom);
        }
        if let Some(inside) = hit_slots(model, geometry, frame, atom, x, y) {
            return Some(inside);
        }
        let middle = middle_of(model, geometry, frame, atom, rect);
        return Some(if x >= middle {
            atom
        } else {
            i.checked_sub(1).map_or(atom, |p| atoms[p])
        });
    }
    None
}

/// The first of an atom's slots, in their order, that holds the point.
fn hit_slots(
    model: &Model,
    geometry: &EditorGeometry,
    frame: &Frame,
    atom: AtomId,
    x: i64,
    y: i64,
) -> Option<AtomId> {
    for key in order(atom, model) {
        let atoms = slot_atoms(&model.tree, Slot { owner: atom, key }).to_vec();
        if let Some(hit) = hit_slot(model, geometry, frame, &atoms, x, y) {
            return Some(hit);
        }
    }
    None
}

/// The caret stop a page point means in a laid-out formula (AxMath's rule; None: nothing to stand at, which only a
/// formula without stops gives).
pub fn hit_test(model: &Model, frame: &Frame, page_x: f64, page_y: f64) -> Option<usize> {
    let geometry = model.geometry.as_ref()?;
    let stops = allowed_stops(model);
    let first = *stops.first()?;
    let last = *stops.last()?;
    let s = frame.scale;
    let (x, y) = (trunc(page_x * s), trunc(page_y * s));
    let root = model.root;
    let body = model
        .tree
        .branch(root, BranchName::Body)
        .cloned()
        .unwrap_or_default();
    let Some(hit) = hit_slot(model, geometry, frame, &body, x, y) else {
        // beside every atom: the start or the end of the formula
        let start_x = geometry
            .stops
            .get(first)
            .and_then(Option::as_ref)
            .map_or(0, |c| {
                trunc(
                    frame
                        .page_of(Rect {
                            x0: c.x,
                            x1: c.x,
                            y0: c.top,
                            y1: c.bottom,
                        })
                        .x0
                        * s,
                )
            });
        return Some(if x < start_x { first } else { last });
    };
    let stop = model.offset_of(hit)?;
    if stops.contains(&stop) {
        return Some(stop);
    }
    // inside something the caret does not enter (an accent's base, a macro's expansion): before or after the nearest
    // enclosing atom it may stand beside
    let mut atom = Some(hit);
    while let Some(a) = atom.filter(|&a| a != root) {
        let after = model.offset_of(a);
        let before = left_sibling(&model.tree, a).and_then(|l| model.offset_of(l));
        let ok_after = after.is_some_and(|o| stops.contains(&o));
        let ok_before = before.is_some_and(|o| stops.contains(&o));
        if ok_after || ok_before {
            if ok_after && ok_before {
                if let Some(rect) = hit_rect(model, geometry, frame, a) {
                    return if x >= middle_of(model, geometry, frame, a, rect) {
                        after
                    } else {
                        before
                    };
                }
            }
            return if ok_after { after } else { before };
        }
        atom = model.tree.atom(a).parent;
    }
    Some(last)
}

// --------------------------------------------------------- double clicks --

fn inside(b: &Rect, p: FormulaPoint, pad: f64) -> bool {
    p.x >= b.x0 - pad && p.x <= b.x1 + pad && p.y >= b.y0 - pad && p.y <= b.y1 + pad
}

/// The innermost atom whose box holds the point (the root when none does).
fn atom_at(model: &Model, geometry: &EditorGeometry, p: FormulaPoint) -> AtomId {
    let mut atom = model.root;
    loop {
        let mut best = None;
        let mut best_area = f64::INFINITY;
        for key in order(atom, model) {
            for item in slot_items(&model.tree, Slot { owner: atom, key }) {
                let Some(r) = region_of(model, geometry, item) else {
                    continue;
                };
                if !inside(&r, p, 0.0) {
                    continue;
                }
                let area = (r.x1 - r.x0) * (r.y1 - r.y0);
                if area < best_area {
                    best = Some(item);
                    best_area = area;
                }
            }
        }
        match best {
            Some(b) => atom = b,
            None => return atom,
        }
    }
}

/// Whether the point is on an empty slot's marker (a stop the caret may stand at).
fn on_marker(model: &Model, geometry: &EditorGeometry, p: FormulaPoint, allowed: &[usize]) -> bool {
    geometry.markers.iter().any(|(&placeholder, m)| {
        inside(m, p, (MARKER_REACH * (m.y1 - m.y0)) / MARKER_EM)
            && left_sibling(&model.tree, placeholder)
                .and_then(|b| model.offset_of(b))
                .is_some_and(|s| allowed.contains(&s))
    })
}

/// Beside the formula, as beside a line of text: its first stop left of it, its last stop right of it.
fn beside(geometry: &EditorGeometry, stops: &[usize], p: FormulaPoint) -> bool {
    let x = |s: usize| {
        geometry
            .stops
            .get(s)
            .and_then(Option::as_ref)
            .map_or(0.0, |c| c.x)
    };
    let (first, last) = (x(stops[0]), x(*stops.last().expect("stops")));
    p.x < first.min(0.0) || p.x > geometry.width.max(last)
}

/// The item a double click selects: the glyph or structure under the point (None: none).
pub fn item_at(model: &Model, p: FormulaPoint) -> Option<AtomId> {
    let geometry = model.geometry.as_ref()?;
    let stops = allowed_stops(model);
    if stops.is_empty() || beside(geometry, &stops, p) || on_marker(model, geometry, p, &stops) {
        return None;
    }
    let mut atom = Some(atom_at(model, geometry, p));
    while let Some(a) = atom.filter(|&a| a != model.root) {
        let before = left_sibling(&model.tree, a).and_then(|l| model.offset_of(l));
        let after = model.offset_of(a);
        if before.is_some_and(|b| stops.contains(&b)) && after.is_some_and(|o| stops.contains(&o)) {
            return Some(a);
        }
        atom = model.tree.atom(a).parent;
    }
    None
}
