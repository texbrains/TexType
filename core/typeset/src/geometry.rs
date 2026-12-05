//! Editor geometry (ui/kernel/EDITING.md §5): where every caret stop, empty-slot marker and atom of an edited formula
//! is, in formula units (sp; x from the formula's left edge, y down from its baseline). The editing core draws,
//! hit-tests and anchors popovers with these numbers. Ported from ui/kernel/src/layout/editor-geometry.ts and the
//! regions of painter.ts; the operand rule is crate::operand.

use crate::nodes::Tag;
use crate::operand::{self, Token};
use crate::parse::atoms::array::array_data;
use crate::parse::{AtomId, AtomType, Branch, BranchName, Tree};
use crate::shipout::ShipResult;
use std::cell::RefCell;
use std::collections::HashMap;

const EM: f64 = 10.0 * 65536.0;
const TEN_PT: f64 = 10.0 * 65536.0;
/// carets of neighbouring stops closer than this look like one (about 0.6px)
const SAME_PLACE: f64 = 0.02 * EM;
/// how far apart such stops are drawn, in em of the slot's size (a little more than the bar's 0.08em width)
const STOP_GAP: f64 = 0.1 * EM;
/// half the caret bar's width (the bar is 0.08em of the slot's size)
const BAR_HALF: f64 = 0.04 * EM;
/// room below a region's box for the L-shaped caret's line (0.05em thick, at least 1px)
const LINE_ROOM: f64 = 0.06 * EM;

/// JavaScript's Math.round.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// The caret bar, in every slot: from `up` above the baseline the caret stands on to `down` below it, scaled with the
/// slot's size. It never stretches to the slot's content. An empty slot's marker spans the same band, `marker_width`
/// wide. `strut`: the height and depth of an empty formula (amsmath's \Mathstrut@). All in sp at 10pt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretMetrics {
    pub up: f64,
    pub down: f64,
    pub marker_width: f64,
    pub strut_height: f64,
    pub strut_depth: f64,
}

/// Computer Modern: 0.71em up (the height of a "d" and 0.0156em), 0.05em down, 0.4em markers.
pub const CM_CARET: CaretMetrics = CaretMetrics {
    up: 0.71 * EM,
    down: 0.05 * EM,
    marker_width: 0.4 * EM,
    strut_height: 0.75 * EM,
    strut_depth: 0.25 * EM,
};

/// What a profile's caret is measured from: the roman "d"'s height, the \Mathstrut@ parenthesis, the math italic
/// "x"'s width (sp at 10pt).
#[derive(Debug, Clone, Copy)]
pub struct CaretFonts {
    pub d_height: f64,
    pub paren_height: f64,
    pub paren_depth: f64,
    pub x_width: f64,
}

/// A profile's caret, in the proportions of Computer Modern's (Computer Modern's own fonts give CM_CARET exactly).
pub fn caret_metrics(fonts: CaretFonts) -> CaretMetrics {
    const CM_D: f64 = 455111.0; // height of "d" in cmr10, sp at 10pt
    const CM_X: f64 = 374556.0; // width of "x" in cmmi10
    CaretMetrics {
        up: CM_CARET.up + (fonts.d_height - CM_D),
        down: (CM_CARET.down * fonts.paren_depth) / CM_CARET.strut_depth,
        marker_width: (CM_CARET.marker_width * fonts.x_width) / CM_X,
        strut_height: fonts.paren_height,
        strut_depth: fonts.paren_depth,
    }
}

/// The TeX box of an atom (or a run tag): the union of its glyphs, rules and boxes (sp, y down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub baseline: f64,
    /// font size / 10pt of the atom's first glyph (1 for display/text)
    pub scale: f64,
    pub has_glyph: bool,
}

/// Regions by tag, in the order they were first met (which region's baseline a parent takes depends on it).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Regions {
    order: Vec<u32>,
    by_tag: HashMap<u32, Region>,
}

impl Regions {
    pub fn get(&self, tag: u32) -> Option<&Region> {
        self.by_tag.get(&tag)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, &Region)> {
        self.order.iter().map(|t| (*t, &self.by_tag[t]))
    }

    fn get_mut(&mut self, tag: u32) -> Option<&mut Region> {
        self.by_tag.get_mut(&tag)
    }

    pub fn set(&mut self, tag: u32, r: Region) {
        if self.by_tag.insert(tag, r).is_none() {
            self.order.push(tag);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn grow(
        &mut self,
        tag: Tag,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        baseline: f64,
        scale: f64,
        glyph: bool,
    ) {
        let Some(tag) = tag else { return };
        match self.get_mut(tag) {
            None => self.set(
                tag,
                Region {
                    x0,
                    y0,
                    x1,
                    y1,
                    baseline,
                    scale,
                    has_glyph: glyph,
                },
            ),
            Some(r) => {
                r.x0 = r.x0.min(x0);
                r.y0 = r.y0.min(y0);
                r.x1 = r.x1.max(x1);
                r.y1 = r.y1.max(y1);
                if glyph && !r.has_glyph {
                    r.baseline = baseline;
                    r.scale = scale;
                    r.has_glyph = true;
                }
            }
        }
    }
}

/// The TeX box of every tagged atom (union of its glyphs, rules and boxes). Its baseline is that of the atom's
/// outermost box (which sits on the line that contains the atom), or of its first glyph when it has no box.
pub fn compute_regions(ship: &ShipResult, strut_height: f64, strut_depth: f64) -> Regions {
    let mut map = Regions::default();
    let mut from_box: Vec<u32> = Vec::new();
    for b in &ship.boxes {
        let bx = b.boxed;
        let Some(tag) = bx.tag else { continue };
        map.grow(
            Some(tag),
            b.x as f64,
            (b.y - bx.height) as f64,
            (b.x + bx.width) as f64,
            (b.y + bx.depth) as f64,
            b.y as f64,
            1.0,
            false,
        );
        from_box.push(tag);
    }
    for g in &ship.glyphs {
        let f = &g.font;
        let i = f.char_info(g.ch);
        let scale = f.size as f64 / TEN_PT;
        let boxed = g.tag.is_some_and(|t| from_box.contains(&t));
        if boxed {
            // keep the box baseline; take the font scale of the first glyph
            if let Some(r) = g.tag.and_then(|t| map.get_mut(t)) {
                if !r.has_glyph {
                    r.scale = scale;
                    r.has_glyph = true;
                }
            }
        }
        map.grow(
            g.tag,
            g.x as f64,
            (g.y - f.char_height(&i)) as f64,
            (g.x + f.char_width(&i)) as f64,
            (g.y + f.char_depth(&i)) as f64,
            g.y as f64,
            scale,
            !boxed,
        );
    }
    for r in &ship.rules {
        map.grow(
            r.tag,
            r.x as f64,
            r.y as f64,
            (r.x + r.width) as f64,
            (r.y + r.height) as f64,
            (r.y + r.height) as f64,
            1.0,
            false,
        );
    }
    // a character's italic correction: the caret after a slanted letter stands past its overhang
    for sp in &ship.spans {
        if !sp.italic {
            continue;
        }
        if let Some(r) = sp.tag.and_then(|t| map.get_mut(t)) {
            r.x1 = r.x1.max((sp.x + sp.width) as f64);
        }
    }
    // glue and kerns (spacing atoms): the height of the \Mathstrut@ parenthesis
    for sp in &ship.spans {
        if sp.tag.is_some_and(|t| map.get(t).is_some()) {
            continue;
        }
        map.grow(
            sp.tag,
            sp.x as f64,
            sp.y as f64 - strut_height,
            (sp.x + sp.width) as f64,
            sp.y as f64 + strut_depth,
            sp.y as f64,
            1.0,
            false,
        );
    }
    map
}

/// Every atom's region grows to cover its descendants' (up to `stop`, not the root).
pub fn propagate_regions(tree: &Tree, regions: &mut Regions, stop: Option<AtomId>) {
    let snapshot: Vec<(u32, Region)> = regions.iter().map(|(t, r)| (t, *r)).collect();
    for (tag, r) in snapshot {
        let Some(atom) = atom_of(tree, tag) else {
            continue;
        };
        let mut p = tree.atom(atom).parent;
        while let Some(parent) = p {
            if Some(parent) == stop || tree.is(parent, AtomType::Root) {
                break;
            }
            match regions.get_mut(parent.0) {
                None => regions.set(
                    parent.0,
                    Region {
                        has_glyph: false,
                        ..r
                    },
                ),
                Some(q) => {
                    q.x0 = q.x0.min(r.x0);
                    q.y0 = q.y0.min(r.y0);
                    q.x1 = q.x1.max(r.x1);
                    q.y1 = q.y1.max(r.y1);
                }
            }
            p = tree.atom(parent).parent;
        }
    }
}

/// The atom a tag stands for (not a run tag, and an atom of this tree).
fn atom_of(tree: &Tree, tag: u32) -> Option<AtomId> {
    crate::layout::Adapter::tag_atom(Some(tag)).filter(|a| (a.0 as usize) < tree.atoms.len())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// The box of a caret stop's slot content: the L-shaped caret's bar is as tall as it, its underline runs along its foot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretRegion {
    pub x0: f64,
    pub x1: f64,
    pub top: f64,
    pub bottom: f64,
}

/// Where the bar stands: centred on the boundary, or left of it, touching an empty slot's marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Center,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaretGeometry {
    /// the boundary the caret stands at
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
    /// the slot's content box (not for the stop of an empty slot, whose marker is its box)
    pub region: Option<CaretRegion>,
    /// the caret stands after an item of its slot: the underline under the whole region is drawn
    pub underline: bool,
    pub baseline: f64,
    /// font scale of the slot (1 text, 0.7 script, 0.5 scriptscript)
    pub scale: f64,
    pub side: Side,
    /// the stop is an empty slot: the placeholder whose marker the caret touches
    pub empty: Option<AtomId>,
    /// the ways the caret can stand at this one place, innermost first (only at the end of a big operator's operand)
    pub levels: Option<Vec<CaretGeometry>>,
}

/// How far the whole caret reaches vertically (sp, y down from the baseline): the bar as tall as its region and, with
/// the underline, the line below the region's box.
pub fn caret_reach(c: &CaretGeometry) -> (f64, f64) {
    match c.region {
        None => (c.top, c.bottom),
        Some(r) => (
            c.top.min(r.top),
            c.bottom.max(
                r.bottom
                    + if c.underline {
                        LINE_ROOM * c.scale
                    } else {
                        0.0
                    },
            ),
        ),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditorGeometry {
    pub width: f64,
    /// height and depth of the drawn box: the TeX box grown to cover every marker and caret position
    pub height: f64,
    pub depth: f64,
    /// how far the carets reach right of the TeX box
    pub right: f64,
    /// caret geometry of every offset (index = offset)
    pub stops: Vec<Option<CaretGeometry>>,
    /// empty-slot markers, by placeholder atom
    pub markers: HashMap<AtomId, Rect>,
    /// each atom's region: its own material and its descendants'
    pub regions: Regions,
}

/// The formula's atoms in offset order (the editing model's): `at(offset)`.
pub trait GeometryModel {
    fn at(&self, offset: usize) -> Option<AtomId>;
    fn last_offset(&self) -> usize;
}

/// What the geometry reads of one laid-out formula.
pub struct Laid<'t> {
    pub tree: &'t Tree,
    pub ship: &'t ShipResult<'t>,
    pub regions: &'t Regions,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    /// the font scale each atom was set at (the typesetter records it for editor layouts)
    pub scales: &'t HashMap<u32, f64>,
}

/// The atoms of a slot (a named branch or an array cell), the start atom included.
pub fn slot(tree: &Tree, owner: AtomId, branch: Branch) -> &[AtomId] {
    match branch {
        Branch::Named(name) => tree.branch(owner, name).map_or(&[], Vec::as_slice),
        Branch::Cell(r, c) => array_data(tree, owner)
            .and_then(|d| d.rows.get(r)?.get(c)?.as_deref())
            .unwrap_or(&[]),
    }
}

fn has_branches(tree: &Tree, a: AtomId) -> bool {
    BranchName::ALL.iter().any(|&n| tree.branch(a, n).is_some()) || array_data(tree, a).is_some()
}

fn is_placeholder(tree: &Tree, a: AtomId) -> bool {
    tree.is(a, AtomType::Placeholder) || tree.is(a, AtomType::Prompt)
}

fn siblings(tree: &Tree, a: AtomId) -> &[AtomId] {
    let at = tree.atom(a);
    match (at.parent, at.parent_branch) {
        (Some(p), Some(b)) => slot(tree, p, b),
        _ => &[],
    }
}

/// A slot as a key: its owner and branch.
type SlotKey = (AtomId, (u8, usize, usize));

fn branch_key(b: Branch) -> (u8, usize, usize) {
    match b {
        Branch::Named(n) => (0, n as usize, 0),
        Branch::Cell(r, c) => (1, r, c),
    }
}

/// What an item of a row is to the operand rule.
fn operand_token(tree: &Tree, a: AtomId, next: Option<AtomId>) -> Token {
    if tree.is(a, AtomType::Space) || tree.is(a, AtomType::Spacing) {
        return Token::Space;
    }
    if has_branches(tree, a) {
        return Token::Other;
    }
    let text = tree.atom(a).value.as_deref().unwrap_or("");
    if operand::is_differential(text) {
        return if next.is_some_and(|n| tree.is(n, AtomType::Mord)) {
            Token::Differential
        } else {
            Token::Other
        };
    }
    let t = tree.atom(a).type_;
    if matches!(
        t,
        Some(
            AtomType::Mopen
                | AtomType::Mclose
                | AtomType::Mrel
                | AtomType::Mbin
                | AtomType::Mpunct
                | AtomType::Mord
        )
    ) {
        return operand::token_of_operator(text);
    }
    Token::Other
}

/// A big operator's operand: the items after the operator that it applies to.
struct OperandGroup {
    op: AtomId,
    items: Vec<AtomId>,
    owner: AtomId,
    branch: Branch,
}

fn operand_groups(
    tree: &Tree,
    model: &dyn GeometryModel,
    has_material: &dyn Fn(AtomId) -> bool,
) -> Vec<OperandGroup> {
    let mut out = Vec::new();
    for offset in 0..=model.last_offset() {
        let Some(first) = model.at(offset) else {
            continue;
        };
        let at = tree.atom(first);
        let (Some(owner), Some(branch)) = (at.parent, at.parent_branch) else {
            continue;
        };
        if !tree.is(first, AtomType::First) {
            continue;
        }
        let items: Vec<AtomId> = slot(tree, owner, branch)
            .iter()
            .copied()
            .filter(|&x| !tree.is(x, AtomType::First))
            .collect();
        if !items
            .iter()
            .any(|&x| tree.is(x, AtomType::ExtensibleSymbol))
        {
            continue;
        }
        let tokens: Vec<Token> = (0..items.len())
            .map(|i| operand_token(tree, items[i], items.get(i + 1).copied()))
            .collect();
        let mut found: Vec<(usize, usize)> = Vec::new();
        let mut ops: Vec<AtomId> = Vec::new();
        for (index, &op) in items.iter().enumerate() {
            if tree.is(op, AtomType::ExtensibleSymbol) {
                let integral = operand::is_integral(tree.atom(op).value.as_deref().unwrap_or(""));
                found.push((index + 1, operand::scope(&tokens, index + 1, integral)));
                ops.push(op);
            }
        }
        operand::keep_nested(&mut found);
        for (&(from, to), &op) in found.iter().zip(&ops) {
            let operand = items[from..to].to_vec();
            if operand.iter().any(|&a| has_material(a)) {
                out.push(OperandGroup {
                    op,
                    items: operand,
                    owner,
                    branch,
                });
            }
        }
    }
    out
}

/// The editor geometry of a laid-out formula. `with_regions`: the stops carry their regions (the L-shaped caret);
/// not for a formula set on several lines.
pub fn build_editor_geometry(
    model: &dyn GeometryModel,
    laid: &Laid,
    caret: CaretMetrics,
    with_regions: bool,
) -> EditorGeometry {
    let (tree, ship, regions) = (laid.tree, laid.ship, laid.regions);
    let region = |a: AtomId| regions.get(a.0);
    let mut markers: HashMap<AtomId, Rect> = HashMap::new();
    let line_cache: RefCell<HashMap<AtomId, f64>> = RefCell::new(HashMap::new());
    let scale_cache: RefCell<HashMap<SlotKey, f64>> = RefCell::new(HashMap::new());
    // the box TeX made of each slot (a field), by the slot's start atom
    let mut slot_boxes: HashMap<u32, (f64, f64)> = HashMap::new();
    for b in &ship.boxes {
        if let Some(first) = b.boxed.first_tag {
            slot_boxes.entry(first).or_insert((b.x as f64, b.y as f64));
        }
    }

    // the line an atom's own material sits on (a big operator centred on the axis stays on its line; an
    // empty-nucleus subsup belongs to its nucleus)
    fn baseline_of(
        tree: &Tree,
        ship: &ShipResult,
        regions: &Regions,
        cache: &RefCell<HashMap<AtomId, f64>>,
        a: AtomId,
    ) -> f64 {
        if let Some(&v) = cache.borrow().get(&a) {
            return v;
        }
        let mut v = None;
        if tree.is(a, AtomType::Subsup) {
            let sibs = siblings(tree, a);
            if let Some(i) = sibs.iter().position(|&x| x == a) {
                if i > 0 && !tree.is(sibs[i - 1], AtomType::First) {
                    v = Some(baseline_of(tree, ship, regions, cache, sibs[i - 1]));
                }
            }
        }
        let v = v
            .or_else(|| ship.line_of.get(&a.0).map(|&l| l as f64))
            .unwrap_or_else(|| regions.get(a.0).map_or(0.0, |r| r.baseline));
        cache.borrow_mut().insert(a, v);
        v
    }
    let baseline = |a: AtomId| baseline_of(tree, ship, regions, &line_cache, a);

    // the font scale an atom is set at: that of the style TeX set it in, else that of its own character
    let own_scale = |a: AtomId| -> Option<f64> {
        if let Some(&s) = laid.scales.get(&a.0) {
            return Some(s);
        }
        if has_branches(tree, a) {
            return None;
        }
        region(a).filter(|r| r.has_glyph).map(|r| r.scale)
    };

    // the font scale of a slot: that of its first item, else its parent slot's
    fn slot_scale(
        tree: &Tree,
        cache: &RefCell<HashMap<SlotKey, f64>>,
        own_scale: &dyn Fn(AtomId) -> Option<f64>,
        owner: Option<AtomId>,
        branch: Option<Branch>,
    ) -> f64 {
        let (Some(owner), Some(branch)) = (owner, branch) else {
            return 1.0;
        };
        if tree.is(owner, AtomType::Root) {
            return 1.0;
        }
        let key = (owner, branch_key(branch));
        if let Some(&s) = cache.borrow().get(&key) {
            return s;
        }
        let mut s = None;
        for &item in slot(tree, owner, branch) {
            if tree.is(item, AtomType::First) {
                continue;
            }
            s = own_scale(item);
            if s.is_some() {
                break;
            }
        }
        let at = tree.atom(owner);
        let s =
            s.unwrap_or_else(|| slot_scale(tree, cache, own_scale, at.parent, at.parent_branch));
        cache.borrow_mut().insert(key, s);
        s
    }
    let slot_scale_of = |owner: Option<AtomId>, branch: Option<Branch>| {
        slot_scale(tree, &scale_cache, &own_scale, owner, branch)
    };
    // the caret beside an atom has the atom's scale, else its slot's
    let scale_of = |a: AtomId| {
        own_scale(a).unwrap_or_else(|| {
            let at = tree.atom(a);
            slot_scale_of(at.parent, at.parent_branch)
        })
    };

    for (tag, r) in regions.iter() {
        let Some(a) = atom_of(tree, tag) else {
            continue;
        };
        if !is_placeholder(tree, a) {
            continue;
        }
        let s = r.scale;
        let cx = (r.x0 + r.x1) / 2.0;
        let base = baseline(a);
        markers.insert(
            a,
            Rect {
                x0: round(cx - (caret.marker_width * s) / 2.0),
                x1: round(cx + (caret.marker_width * s) / 2.0),
                y0: round(base - caret.up * s),
                y1: round(base + caret.down * s),
            },
        );
    }

    let band = |base: f64, s: f64| (base - caret.up * s, base + caret.down * s);

    // the box of a slot's content: its items' regions and a line's strut at the slot's size
    let region_cache: RefCell<HashMap<SlotKey, Option<CaretRegion>>> = RefCell::new(HashMap::new());
    let content_region =
        |items: &mut dyn Iterator<Item = AtomId>, s: &dyn Fn() -> f64| -> Option<CaretRegion> {
            let (mut x0, mut x1, mut y0, mut y1) = (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            );
            let mut line = None;
            for item in items {
                if tree.is(item, AtomType::First) || is_placeholder(tree, item) {
                    continue;
                }
                let Some(r) = region(item) else { continue };
                x0 = x0.min(r.x0);
                x1 = x1.max(r.x1);
                y0 = y0.min(r.y0);
                y1 = y1.max(r.y1);
                if line.is_none() {
                    line = Some(baseline(item));
                }
            }
            let line = line?;
            if x1 < x0 {
                return None;
            }
            let s = s();
            Some(CaretRegion {
                x0,
                x1,
                top: y0.min(line - caret.strut_height * s),
                bottom: y1.max(line + caret.strut_depth * s),
            })
        };
    let region_of = |owner: Option<AtomId>, branch: Option<Branch>| -> Option<CaretRegion> {
        let (Some(owner), Some(branch)) = (owner, branch) else {
            return None;
        };
        if !with_regions {
            return None;
        }
        let key = (owner, branch_key(branch));
        if let Some(found) = region_cache.borrow().get(&key) {
            return *found;
        }
        let found = content_region(&mut slot(tree, owner, branch).iter().copied(), &|| {
            slot_scale_of(Some(owner), Some(branch))
        });
        region_cache.borrow_mut().insert(key, found);
        found
    };

    let mut stops: Vec<Option<CaretGeometry>> = Vec::new();
    for offset in 0..=model.last_offset() {
        let Some(a) = model.at(offset) else {
            stops.push(None);
            continue;
        };
        let at = tree.atom(a);
        let (owner, branch) = (at.parent, at.parent_branch);
        let items: Vec<AtomId> = match (owner, branch) {
            (Some(o), Some(b)) => slot(tree, o, b)
                .iter()
                .copied()
                .filter(|&x| !tree.is(x, AtomType::First))
                .collect(),
            _ => Vec::new(),
        };
        if tree.is(a, AtomType::First) {
            let only = (items.len() == 1).then(|| items[0]);
            if let Some(only) = only.filter(|&o| is_placeholder(tree, o)) {
                if let Some(m) = markers.get(&only) {
                    stops.push(Some(CaretGeometry {
                        x: m.x0,
                        top: m.y0,
                        bottom: m.y1,
                        region: None,
                        underline: false,
                        baseline: baseline(only),
                        scale: scale_of(only),
                        side: Side::Left,
                        empty: Some(only),
                        levels: None,
                    }));
                    continue;
                }
            }
            if let Some(&lead) = items.iter().find(|&&x| region(x).is_some()) {
                let base = baseline(lead);
                let s = scale_of(lead);
                let (top, bottom) = band(base, s);
                stops.push(Some(CaretGeometry {
                    x: region(lead).map_or(0.0, |r| r.x0),
                    top,
                    bottom,
                    region: region_of(owner, branch),
                    underline: false,
                    baseline: base,
                    scale: s,
                    side: Side::Center,
                    empty: None,
                    levels: None,
                }));
                continue;
            }
            // an empty slot without a marker (a script just opened): at the empty box TeX set for it, at its size
            let slot_box = slot_boxes.get(&a.0).copied();
            let o = owner
                .filter(|&o| !tree.is(o, AtomType::Root))
                .and_then(region);
            let base = slot_box
                .map(|b| b.1)
                .or(o.map(|o| o.baseline))
                .unwrap_or(0.0);
            let s = own_scale(a).unwrap_or_else(|| slot_scale_of(owner, branch));
            let (top, bottom) = band(base, s);
            stops.push(Some(CaretGeometry {
                x: slot_box.map(|b| b.0).or(o.map(|o| o.x0)).unwrap_or(0.0),
                top,
                bottom,
                region: None,
                underline: false,
                baseline: base,
                scale: s,
                side: Side::Center,
                empty: None,
                levels: None,
            }));
            continue;
        }
        let Some(r) = region(a) else {
            // an atom without material (an empty group): where the previous stop is
            let prev = offset.checked_sub(1).and_then(|p| stops[p].clone());
            stops.push(prev.map(|p| CaretGeometry {
                side: Side::Center,
                empty: None,
                underline: p.underline || p.region.is_some(),
                ..p
            }));
            continue;
        };
        let base = baseline(a);
        let mut x = r.x1;
        let sibs = siblings(tree, a);
        let next = sibs
            .iter()
            .position(|&s| s == a)
            .and_then(|i| sibs.get(i + 1).copied());
        let nr = next.and_then(region);
        if next.is_some_and(|n| tree.is(n, AtomType::Subsup)) {
            // before its scripts, also where TeX boxed them with it (an accented letter)
            if let Some(nr) = nr.filter(|nr| nr.x0 < x) {
                x = nr.x0;
            }
        } else if tree.is(a, AtomType::Mbin) || tree.is(a, AtomType::Mrel) {
            // after a binary operator or a relation the caret stands past the operator's space, at the next item
            if let (Some(n), Some(nr)) = (next, nr) {
                if nr.x0 > x && baseline(n) == base {
                    x = nr.x0;
                }
            }
        }
        let s = scale_of(a);
        let (top, bottom) = band(base, s);
        let reg = region_of(owner, branch);
        stops.push(Some(CaretGeometry {
            x,
            top,
            bottom,
            region: reg,
            underline: reg.is_some(),
            baseline: base,
            scale: s,
            side: Side::Center,
            empty: None,
            levels: None,
        }));
    }

    separate_coinciding_stops(tree, model, &mut stops);

    // A big operator's operand has its own region (AxMath: the underline under only the operand while the caret is
    // in it): the stops inside it (and the one right after the operator, its start) are in the operand; at its end
    // the caret can stand inside the operand or outside it (and outside every operand that ends there), at one place:
    // one more way to stand for each, innermost first, a little further right each.
    if with_regions {
        let groups = operand_groups(tree, model, &|a| {
            !is_placeholder(tree, a) && region(a).is_some()
        });
        let group_regions: Vec<Option<CaretRegion>> = groups
            .iter()
            .map(|g| {
                content_region(&mut g.items.iter().copied(), &|| {
                    slot_scale_of(Some(g.owner), Some(g.branch))
                })
            })
            .collect();
        let mut holders: HashMap<AtomId, Vec<usize>> = HashMap::new();
        for (i, g) in groups.iter().enumerate() {
            for &a in std::iter::once(&g.op).chain(&g.items) {
                holders.entry(a).or_default().push(i);
            }
        }
        for (offset, stop) in stops.iter_mut().enumerate() {
            let Some(a) = model.at(offset) else { continue };
            let Some(base) = stop.clone() else {
                continue;
            };
            let Some(held) = holders.get(&a) else {
                continue;
            };
            // innermost first (the operator that stands latest in the row holds the others' items)
            let chain: Vec<usize> = held
                .iter()
                .rev()
                .copied()
                .filter(|&g| group_regions[g].is_some())
                .collect();
            if chain.is_empty() {
                continue;
            }
            let ending = chain
                .iter()
                .filter(|&&g| groups[g].items.last() == Some(&a))
                .count();
            let mut states: Vec<CaretGeometry> = Vec::new();
            for j in 0..=ending {
                let gap = STOP_GAP * base.scale;
                let mut state = CaretGeometry {
                    x: round(base.x + j as f64 * gap),
                    ..base.clone()
                };
                if let Some(&g) = chain.get(j) {
                    state.region = group_regions[g];
                    state.underline = a != groups[g].op;
                }
                states.push(state);
            }
            *stop = Some(if states.len() > 1 {
                CaretGeometry {
                    levels: Some(states.clone()),
                    ..states[0].clone()
                }
            } else {
                states.remove(0)
            });
        }
    }

    // the drawn box covers every marker and every caret position, so nothing is clipped and the line keeps its
    // height wherever the caret goes
    let empty = laid.width == 0.0 && laid.height == 0.0 && laid.depth == 0.0;
    let mut height = if empty {
        caret.strut_height
    } else {
        laid.height
    };
    let mut depth = if empty { caret.strut_depth } else { laid.depth };
    let mut right: f64 = 0.0;
    for m in markers.values() {
        height = height.max(-m.y0);
        depth = depth.max(m.y1);
    }
    for stop in stops.iter().flatten() {
        let all: Vec<&CaretGeometry> = match &stop.levels {
            Some(levels) => levels.iter().collect(),
            None => vec![stop],
        };
        for c in all {
            // (the L-shaped caret reaches the foot of its region and the line below it)
            let (top, bottom) = caret_reach(c);
            height = height.max((-top).ceil());
            depth = depth.max(bottom.ceil());
            right = right.max((c.x + BAR_HALF * c.scale - laid.width).ceil());
        }
    }
    EditorGeometry {
        width: laid.width,
        height,
        depth,
        right,
        stops,
        markers,
        regions: regions.clone(),
    }
}

/// Stops next to each other in key order whose carets would stand on one place (the end of a radicand and the place
/// after the radical): a key press between them would show nothing moving. The stop outside the structure stands a
/// little outside it; at the start of the formula, where nothing is left of it, the stop inside stands a little inside
/// instead. Stops at one depth (an atom without width) stay where they are.
fn separate_coinciding_stops(
    tree: &Tree,
    model: &dyn GeometryModel,
    stops: &mut [Option<CaretGeometry>],
) {
    let depth_of = |offset: usize| {
        let mut depth = 0;
        let mut a = model.at(offset);
        while let Some(x) = a {
            match tree.atom(x).parent {
                Some(p) => {
                    depth += 1;
                    a = Some(p);
                }
                None => break,
            }
        }
        depth
    };
    let together = |a: &Option<CaretGeometry>, b: &Option<CaretGeometry>| match (a, b) {
        (Some(a), Some(b)) => {
            a.empty.is_none()
                && b.empty.is_none()
                && (a.x - b.x).abs() <= SAME_PLACE
                && (a.top - b.top).abs() <= SAME_PLACE
        }
        _ => false,
    };
    let mut k = 0;
    while k < stops.len() {
        let mut end = k + 1;
        while end < stops.len() && together(&stops[k], &stops[end]) {
            end += 1;
        }
        let run = end - k;
        if run > 1 {
            let depths: Vec<i32> = (0..run).map(|i| depth_of(k + i)).collect();
            if depths.iter().any(|&d| d != depths[0]) {
                let first = stops[k].clone().expect("a run starts at a stop");
                let gap = STOP_GAP * first.scale;
                // into a structure (deeper along the run): the stops before it move left of the innermost one,
                // unless that leaves the formula
                let inward = depths[run - 1] > depths[0];
                let shift = if inward && first.x - (run as f64 - 1.0) * gap >= 0.0 {
                    -(run as f64 - 1.0) * gap
                } else {
                    0.0
                };
                for i in 0..run {
                    if let Some(s) = stops[k + i].as_mut() {
                        s.x = round(first.x + shift + i as f64 * gap);
                    }
                }
            }
        }
        k = end;
    }
}
