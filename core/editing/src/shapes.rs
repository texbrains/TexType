//! What the window draws besides the formula (ui/kernel/EDITING.md §5), in formula units (sp, y down from the
//! baseline): the caret (AxMath's L-shaped caret: the bar as tall as the region the caret is in and, once the caret is
//! after an item of it, a line along the region's foot), the empty-slot markers and the selection's boxes.

use crate::model::Model;
use crate::structures::is_placeholder;
use typeset::geometry::{Rect, Side};
use typeset::parse::AtomType;

/// The caret to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretShape {
    /// the boundary the bar stands at
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
    /// the slot's font scale (the bar's width scales with it)
    pub scale: f64,
    /// the bar stands left of the boundary (against an empty slot's marker), else centred on it
    pub left: bool,
    /// the line along the region's foot: from x0 to x1 at `bottom`
    pub line: Option<(f64, f64)>,
}

/// An empty slot's marker.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marker {
    pub rect: Rect,
    /// the caret is in this slot
    pub selected: bool,
}

/// The caret, when one is shown (a collapsed selection or an empty slot; not a range).
pub fn caret(model: &Model) -> Option<CaretShape> {
    let g = model.geometry.as_ref()?;
    if model.selection_is_collapsed() {
        let stop = g.stops.get(model.position())?.as_ref()?;
        let c = match &stop.levels {
            Some(levels) => levels.get(model.caret_level().min(levels.len() - 1))?,
            None => stop,
        };
        return Some(match c.region {
            None => CaretShape {
                x: c.x,
                top: c.top,
                bottom: c.bottom,
                scale: c.scale,
                left: c.side == Side::Left,
                line: None,
            },
            Some(r) => CaretShape {
                x: c.x,
                top: c.top.min(r.top),
                bottom: c.bottom.max(r.bottom),
                scale: c.scale,
                left: c.side == Side::Left,
                line: c.underline.then(|| (r.x0.min(c.x), r.x1.max(c.x))),
            },
        });
    }
    if model.selection_is_placeholder() {
        let p = model.at(model.position().max(model.anchor()))?;
        let m = g.markers.get(&p)?;
        return Some(CaretShape {
            x: m.x0,
            top: m.y0,
            bottom: m.y1,
            scale: g.regions.get(p.0).map_or(1.0, |r| r.scale),
            left: true,
            line: None,
        });
    }
    None
}

/// The empty slots' markers.
pub fn markers(model: &Model) -> Vec<Marker> {
    let Some(g) = model.geometry.as_ref() else {
        return Vec::new();
    };
    let current = model
        .selection_is_placeholder()
        .then(|| model.at(model.position().max(model.anchor())))
        .flatten();
    g.markers
        .iter()
        .map(|(&p, &rect)| Marker {
            rect,
            selected: Some(p) == current,
        })
        .collect()
}

/// The boxes of what is selected (getRangeBounds): the outermost selected items of one slot make one box, their
/// regions' union; items in different slots (cells of a selected range of a matrix) make one box each.
pub fn selection_boxes(model: &Model) -> Vec<Rect> {
    let Some(g) = model.geometry.as_ref() else {
        return Vec::new();
    };
    if model.selection_is_collapsed() || model.selection_is_placeholder() {
        return Vec::new();
    }
    let (lo, hi) = model.range();
    let tree = &model.tree;
    let inside = |offset: Option<usize>| offset.is_some_and(|o| o > lo && o <= hi);
    let mut slots: Vec<(
        Option<typeset::parse::AtomId>,
        Option<typeset::parse::Branch>,
    )> = Vec::new();
    let mut out: Vec<Rect> = Vec::new();
    for offset in lo + 1..=hi {
        let Some(a) = model.at(offset) else { continue };
        if tree.is(a, AtomType::First) || is_placeholder(tree, a) {
            continue;
        }
        let atom = tree.atom(a);
        if inside(atom.parent.and_then(|p| model.offset_of(p))) {
            continue;
        }
        let Some(r) = g.regions.get(a.0) else {
            continue;
        };
        let slot = (atom.parent, atom.parent_branch);
        match slots.iter().position(|s| *s == slot) {
            Some(i) => {
                let b = &mut out[i];
                b.x0 = b.x0.min(r.x0);
                b.x1 = b.x1.max(r.x1);
                b.y0 = b.y0.min(r.y0);
                b.y1 = b.y1.max(r.y1);
            }
            None => {
                slots.push(slot);
                out.push(Rect {
                    x0: r.x0,
                    y0: r.y0,
                    x1: r.x1,
                    y1: r.y1,
                });
            }
        }
    }
    out
}
