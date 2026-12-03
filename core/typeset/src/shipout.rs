//! Absolute positions for a finished box, following hlist_out/vlist_out (tex.web 619-637) exactly, including TeX's
//! cumulative glue rounding. Coordinates are sp; x grows to the right, y grows downward, and the reference point of
//! the outermost box is (0, 0).

use crate::arith::{tex_round, NULL_FLAG};
use crate::nodes::{BoxNode, Leader, Node, Tag, A_LEADERS, C_LEADERS, NORMAL, STRETCHING};
use crate::tfm::Font;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct PlacedGlyph {
    pub font: Font,
    pub ch: i64,
    pub x: i64,
    /// baseline
    pub y: i64,
    pub tag: Tag,
}

#[derive(Debug, Clone)]
pub struct PlacedRule {
    pub x: i64,
    /// top edge
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub tag: Tag,
    pub color: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PlacedBox<'a> {
    pub boxed: &'a BoxNode,
    /// left edge
    pub x: i64,
    /// baseline
    pub y: i64,
}

#[derive(Debug, Clone)]
pub struct PlacedSpan {
    pub x: i64,
    pub width: i64,
    /// baseline
    pub y: i64,
    pub tag: Tag,
    /// a character's italic correction
    pub italic: bool,
}

#[derive(Debug, Default)]
pub struct ShipResult<'a> {
    pub glyphs: Vec<PlacedGlyph>,
    pub rules: Vec<PlacedRule>,
    /// horizontal extent of tagged glue and kerns (for editor regions)
    pub spans: Vec<PlacedSpan>,
    /// every box with its position, outermost first (for editor regions)
    pub boxes: Vec<PlacedBox<'a>>,
    /// The baseline of the line on which each tag's outermost material sits, before any shift of that material.
    pub line_of: HashMap<u32, i64>,
}

const BILLION: f64 = 1_000_000_000.0;

fn vet_glue(g: f64) -> f64 {
    g.clamp(-BILLION, BILLION)
}

pub fn ship_out(b: &BoxNode) -> ShipResult<'_> {
    let mut out = ShipResult::default();
    if let Some(tag) = b.tag {
        out.line_of.insert(tag, 0);
    }
    if b.vertical {
        vlist_out(b, 0, 0, &mut out);
    } else {
        hlist_out(b, 0, 0, &mut out);
    }
    out
}

fn note_line(out: &mut ShipResult, tag: Tag, y: i64) {
    if let Some(tag) = tag {
        out.line_of.entry(tag).or_insert(y);
    }
}

fn hlist_out<'a>(this: &'a BoxNode, left_edge: i64, base_line: i64, out: &mut ShipResult<'a>) {
    out.boxes.push(PlacedBox {
        boxed: this,
        x: left_edge,
        y: base_line,
    });
    let mut cur_h = left_edge;
    let mut cur_g: i64 = 0;
    let mut cur_glue: i64 = 0;
    let (g_order, g_sign) = (this.glue_order, this.glue_sign);
    for p in &this.list {
        note_line(out, p.tag(), base_line);
        match p {
            Node::Char { font, ch, tag } => {
                out.glyphs.push(PlacedGlyph {
                    font: font.clone(),
                    ch: *ch,
                    x: cur_h,
                    y: base_line,
                    tag: *tag,
                });
                cur_h += font.char_width(&font.char_info(*ch));
            }
            Node::Box(b) => {
                if b.list.is_empty() {
                    out.boxes.push(PlacedBox {
                        boxed: b,
                        x: cur_h,
                        y: base_line + b.shift,
                    });
                    cur_h += b.width;
                } else {
                    let edge = cur_h;
                    if b.vertical {
                        vlist_out(b, cur_h, base_line + b.shift, out);
                    } else {
                        hlist_out(b, cur_h, base_line + b.shift, out);
                    }
                    cur_h = edge + b.width;
                }
            }
            Node::Rule(r) => {
                let mut rule_ht = if r.height == NULL_FLAG {
                    this.height
                } else {
                    r.height
                };
                let rule_dp = if r.depth == NULL_FLAG {
                    this.depth
                } else {
                    r.depth
                };
                rule_ht += rule_dp;
                if rule_ht > 0 && r.width > 0 {
                    out.rules.push(PlacedRule {
                        x: cur_h,
                        y: base_line + rule_dp - rule_ht,
                        width: r.width,
                        height: rule_ht,
                        tag: r.tag,
                        color: r.color.clone(),
                    });
                }
                cur_h += r.width;
            }
            Node::Glue(g) => {
                let spec = &g.spec;
                let mut rule_wd = spec.width - cur_g;
                if g_sign != NORMAL {
                    if g_sign == STRETCHING {
                        if spec.stretch_order == g_order {
                            cur_glue += spec.stretch;
                            cur_g = tex_round(vet_glue(this.glue_set * cur_glue as f64));
                        }
                    } else if spec.shrink_order == g_order {
                        cur_glue -= spec.shrink;
                        cur_g = tex_round(vet_glue(this.glue_set * cur_glue as f64));
                    }
                }
                rule_wd += cur_g;
                if g.tag.is_some() && g.subtype < A_LEADERS {
                    out.spans.push(PlacedSpan {
                        x: cur_h,
                        width: rule_wd,
                        y: base_line,
                        tag: g.tag,
                        italic: false,
                    });
                }
                if g.subtype >= A_LEADERS {
                    if let Some(leader) = &g.leader {
                        // tex.web 626-628: output leaders in an hlist
                        match leader.as_ref() {
                            Leader::Rule(lr) => {
                                let mut rule_ht = if lr.height == NULL_FLAG {
                                    this.height
                                } else {
                                    lr.height
                                };
                                let rule_dp = if lr.depth == NULL_FLAG {
                                    this.depth
                                } else {
                                    lr.depth
                                };
                                rule_ht += rule_dp;
                                if rule_ht > 0 && rule_wd > 0 {
                                    out.rules.push(PlacedRule {
                                        x: cur_h,
                                        y: base_line + rule_dp - rule_ht,
                                        width: rule_wd,
                                        height: rule_ht,
                                        tag: g.tag,
                                        color: lr.color.clone(),
                                    });
                                }
                                cur_h += rule_wd;
                                continue;
                            }
                            Leader::Box(lb) => {
                                let leader_wd = lb.width;
                                if leader_wd > 0 && rule_wd > 0 {
                                    rule_wd += 10; // compensate for floating-point rounding
                                    let edge = cur_h + rule_wd;
                                    let mut lx = 0;
                                    if g.subtype == A_LEADERS {
                                        let save_h = cur_h;
                                        cur_h = left_edge
                                            + leader_wd * ((cur_h - left_edge) / leader_wd);
                                        if cur_h < save_h {
                                            cur_h += leader_wd;
                                        }
                                    } else {
                                        let lq = rule_wd / leader_wd;
                                        let lr = rule_wd % leader_wd;
                                        if g.subtype == C_LEADERS {
                                            cur_h += lr / 2;
                                        } else {
                                            lx = lr / (lq + 1);
                                            cur_h += (lr - (lq - 1) * lx) / 2;
                                        }
                                    }
                                    while cur_h + leader_wd <= edge {
                                        let save_h = cur_h;
                                        if lb.vertical {
                                            vlist_out(lb, cur_h, base_line + lb.shift, out);
                                        } else {
                                            hlist_out(lb, cur_h, base_line + lb.shift, out);
                                        }
                                        cur_h = save_h + leader_wd + lx;
                                    }
                                    cur_h = edge - 10;
                                    continue;
                                }
                            }
                        }
                    }
                }
                cur_h += rule_wd;
            }
            Node::Kern(k) => {
                if k.tag.is_some() && k.width > 0 {
                    out.spans.push(PlacedSpan {
                        x: cur_h,
                        width: k.width,
                        y: base_line,
                        tag: k.tag,
                        italic: k.italic,
                    });
                }
                cur_h += k.width;
            }
            Node::Math { width, .. } => cur_h += width,
            Node::Penalty { .. } => {}
        }
    }
}

fn vlist_out<'a>(this: &'a BoxNode, left_edge: i64, base_line: i64, out: &mut ShipResult<'a>) {
    out.boxes.push(PlacedBox {
        boxed: this,
        x: left_edge,
        y: base_line,
    });
    let mut cur_v = base_line - this.height;
    let mut cur_g: i64 = 0;
    let mut cur_glue: i64 = 0;
    let (g_order, g_sign) = (this.glue_order, this.glue_sign);
    for p in &this.list {
        match p {
            Node::Char { .. } => {} // confusion: vlistout (vpack refuses characters)
            Node::Box(b) => {
                note_line(out, b.tag, cur_v + b.height);
                if b.list.is_empty() {
                    out.boxes.push(PlacedBox {
                        boxed: b,
                        x: left_edge + b.shift,
                        y: cur_v + b.height,
                    });
                    cur_v += b.height + b.depth;
                } else {
                    cur_v += b.height;
                    let save_v = cur_v;
                    if b.vertical {
                        vlist_out(b, left_edge + b.shift, cur_v, out);
                    } else {
                        hlist_out(b, left_edge + b.shift, cur_v, out);
                    }
                    cur_v = save_v + b.depth;
                }
            }
            Node::Rule(r) => {
                let rule_ht = r.height + r.depth;
                let rule_wd = if r.width == NULL_FLAG {
                    this.width
                } else {
                    r.width
                };
                cur_v += rule_ht;
                if rule_ht > 0 && rule_wd > 0 {
                    out.rules.push(PlacedRule {
                        x: left_edge,
                        y: cur_v - rule_ht,
                        width: rule_wd,
                        height: rule_ht,
                        tag: r.tag,
                        color: r.color.clone(),
                    });
                }
            }
            Node::Glue(g) => {
                let spec = &g.spec;
                let mut rule_ht = spec.width - cur_g;
                if g_sign != NORMAL {
                    if g_sign == STRETCHING {
                        if spec.stretch_order == g_order {
                            cur_glue += spec.stretch;
                            cur_g = tex_round(vet_glue(this.glue_set * cur_glue as f64));
                        }
                    } else if spec.shrink_order == g_order {
                        cur_glue -= spec.shrink;
                        cur_g = tex_round(vet_glue(this.glue_set * cur_glue as f64));
                    }
                }
                rule_ht += cur_g;
                if g.subtype >= A_LEADERS {
                    if let Some(leader) = &g.leader {
                        // tex.web 635-637: output leaders in a vlist
                        match leader.as_ref() {
                            Leader::Rule(lr) => {
                                let rule_wd = if lr.width == NULL_FLAG {
                                    this.width
                                } else {
                                    lr.width
                                };
                                cur_v += rule_ht;
                                if rule_ht > 0 && rule_wd > 0 {
                                    out.rules.push(PlacedRule {
                                        x: left_edge,
                                        y: cur_v - rule_ht,
                                        width: rule_wd,
                                        height: rule_ht,
                                        tag: g.tag,
                                        color: lr.color.clone(),
                                    });
                                }
                                continue;
                            }
                            Leader::Box(lb) => {
                                let leader_ht = lb.height + lb.depth;
                                if leader_ht > 0 && rule_ht > 0 {
                                    rule_ht += 10;
                                    let edge = cur_v + rule_ht;
                                    let mut lx = 0;
                                    let top_edge = base_line - this.height;
                                    if g.subtype == A_LEADERS {
                                        let save_v = cur_v;
                                        cur_v =
                                            top_edge + leader_ht * ((cur_v - top_edge) / leader_ht);
                                        if cur_v < save_v {
                                            cur_v += leader_ht;
                                        }
                                    } else {
                                        let lq = rule_ht / leader_ht;
                                        let lr = rule_ht % leader_ht;
                                        if g.subtype == C_LEADERS {
                                            cur_v += lr / 2;
                                        } else {
                                            lx = lr / (lq + 1);
                                            cur_v += (lr - (lq - 1) * lx) / 2;
                                        }
                                    }
                                    while cur_v + leader_ht <= edge {
                                        let h = left_edge + lb.shift;
                                        cur_v += lb.height;
                                        let save_v = cur_v;
                                        if lb.vertical {
                                            vlist_out(lb, h, cur_v, out);
                                        } else {
                                            hlist_out(lb, h, cur_v, out);
                                        }
                                        cur_v = save_v - lb.height + leader_ht + lx;
                                    }
                                    cur_v = edge - 10;
                                    continue;
                                }
                            }
                        }
                    }
                }
                cur_v += rule_ht;
            }
            Node::Kern(k) => cur_v += k.width,
            _ => {}
        }
    }
}
