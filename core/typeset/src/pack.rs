//! Packaging (tex.web part 33): hpack and vpackage, without the diagnostics.

use crate::arith::MAX_DIMEN;
use crate::nodes::{
    BoxNode, Leader, Node, Tag, A_LEADERS, FIL, FILL, FILLL, NORMAL, SHRINKING, STRETCHING,
};

pub const EXACTLY: u8 = 0;
pub const ADDITIONAL: u8 = 1;

fn order(total: &[i64; 4]) -> usize {
    if total[FILLL] != 0 {
        FILLL
    } else if total[FILL] != 0 {
        FILL
    } else if total[FIL] != 0 {
        FIL
    } else {
        0
    }
}

/// Sets the glue of a box whose list wants `x` more (positive) or less (negative) than its natural size.
fn set_glue(r: &mut BoxNode, x: i64, stretch: &[i64; 4], shrink: &[i64; 4]) {
    if x == 0 {
        return;
    }
    if x > 0 {
        let o = order(stretch);
        r.glue_order = o;
        r.glue_sign = STRETCHING;
        if stretch[o] != 0 {
            r.glue_set = x as f64 / stretch[o] as f64;
        } else {
            r.glue_sign = NORMAL;
            r.glue_set = 0.0;
        }
        return;
    }
    let o = order(shrink);
    r.glue_order = o;
    r.glue_sign = SHRINKING;
    if shrink[o] != 0 {
        r.glue_set = (-x) as f64 / shrink[o] as f64;
    } else {
        r.glue_sign = NORMAL;
        r.glue_set = 0.0;
    }
    if shrink[o] < -x && o == 0 && !r.list.is_empty() {
        r.glue_set = 1.0;
    }
}

fn leader_size(leader: &Leader) -> (i64, i64, i64) {
    match leader {
        Leader::Box(b) => (b.width, b.height, b.depth),
        Leader::Rule(r) => (r.width, r.height, r.depth),
    }
}

/// What hpack adds up over a list: natural width, height, depth, total stretch and shrink by order.
fn hlist_totals(list: &[Node]) -> (i64, i64, i64, [i64; 4], [i64; 4]) {
    let (mut h, mut d, mut x) = (0, 0, 0);
    let mut stretch = [0i64; 4];
    let mut shrink = [0i64; 4];
    for p in list {
        match p {
            Node::Char { font, ch, .. } => {
                let i = font.char_info(*ch);
                x += font.char_width(&i);
                let s = font.char_height(&i);
                if s > h {
                    h = s;
                }
                let dd = font.char_depth(&i);
                if dd > d {
                    d = dd;
                }
            }
            Node::Box(b) => {
                x += b.width;
                if b.height - b.shift > h {
                    h = b.height - b.shift;
                }
                if b.depth + b.shift > d {
                    d = b.depth + b.shift;
                }
            }
            Node::Rule(r) => {
                x += r.width;
                if r.height > h {
                    h = r.height;
                }
                if r.depth > d {
                    d = r.depth;
                }
            }
            Node::Glue(g) => {
                x += g.spec.width;
                stretch[g.spec.stretch_order] += g.spec.stretch;
                shrink[g.spec.shrink_order] += g.spec.shrink;
                if g.subtype >= A_LEADERS {
                    if let Some(leader) = &g.leader {
                        let (_, lh, ld) = leader_size(leader);
                        if lh > h {
                            h = lh;
                        }
                        if ld > d {
                            d = ld;
                        }
                    }
                }
            }
            Node::Kern(k) => x += k.width,
            Node::Math { width, .. } => x += width,
            Node::Penalty { .. } => {}
        }
    }
    (x, h, d, stretch, shrink)
}

/// The height and depth hpack would give a list (what the math typesetter measures without packing).
pub fn hlist_extent(list: &[Node]) -> (i64, i64) {
    let (_, h, d, _, _) = hlist_totals(list);
    (h, d)
}

/// hpack(p, w, m): with m=ADDITIONAL and w=0 this is hpack(p, natural).
pub fn hpack(list: Vec<Node>, w: i64, m: u8, tag: Tag) -> BoxNode {
    let (x, h, d, stretch, shrink) = hlist_totals(&list);
    let mut r = BoxNode {
        height: h,
        depth: d,
        list,
        tag,
        ..crate::nodes::new_null_box(tag)
    };
    let w = if m == ADDITIONAL { x + w } else { w };
    r.width = w;
    set_glue(&mut r, w - x, &stretch, &shrink);
    r
}

/// hpack(p, natural).
pub fn hpack_natural(list: Vec<Node>, tag: Tag) -> BoxNode {
    hpack(list, 0, ADDITIONAL, tag)
}

/// vpackage(p, h, m, l); vpack(p, natural) = vpackage(p, 0, ADDITIONAL, MAX_DIMEN).
pub fn vpackage(list: Vec<Node>, h: i64, m: u8, l: i64, tag: Tag) -> Result<BoxNode, String> {
    let (mut w, mut d, mut x) = (0, 0, 0);
    let mut stretch = [0i64; 4];
    let mut shrink = [0i64; 4];
    for p in &list {
        match p {
            Node::Char { .. } => return Err("vpack: character node in a vertical list".into()),
            Node::Box(b) => {
                x += d + b.height;
                d = b.depth;
                if b.width + b.shift > w {
                    w = b.width + b.shift;
                }
            }
            Node::Rule(r) => {
                x += d + r.height;
                d = r.depth;
                if r.width > w {
                    w = r.width;
                }
            }
            Node::Glue(g) => {
                x += d;
                d = 0;
                x += g.spec.width;
                stretch[g.spec.stretch_order] += g.spec.stretch;
                shrink[g.spec.shrink_order] += g.spec.shrink;
                if g.subtype >= A_LEADERS {
                    if let Some(leader) = &g.leader {
                        let (lw, _, _) = leader_size(leader);
                        if lw > w {
                            w = lw;
                        }
                    }
                }
            }
            Node::Kern(k) => {
                x += d + k.width;
                d = 0;
            }
            _ => {}
        }
    }
    let mut r = BoxNode {
        vertical: true,
        width: w,
        list,
        ..crate::nodes::new_null_box(tag)
    };
    if d > l {
        x = x + d - l;
        r.depth = l;
    } else {
        r.depth = d;
    }
    let h = if m == ADDITIONAL { x + h } else { h };
    r.height = h;
    set_glue(&mut r, h - x, &stretch, &shrink);
    Ok(r)
}

pub fn vpack(list: Vec<Node>, tag: Tag) -> Result<BoxNode, String> {
    vpackage(list, 0, ADDITIONAL, MAX_DIMEN, tag)
}
