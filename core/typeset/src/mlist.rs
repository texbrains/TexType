//! TeX's math typesetting (tex.web part 36; part 34 is noads.rs, part 35 math_subroutines.rs), ported literally,
//! including the e-TeX changes that pdfTeX (and therefore `latex`) uses for \middle. Every node created while
//! translating a noad gets that noad's tag, so the editor can find which atom produced which glyphs.

use crate::arith::{div, half, js_round};
use crate::math_subroutines::{Result, Typesetter};
use crate::noads::*;
use crate::nodes::{
    new_character, new_glue, new_kern, new_null_box, new_penalty, BoxNode, KernNode, Node,
    COND_MATH_GLUE, GLUE_NODE, KERN_NODE, MU_GLUE, NORMAL, PENALTY_NODE, RULE_NODE,
};
use crate::pack::{hlist_extent, hpack_natural, vpack};
use crate::tfm::{KERN_FLAG, LIG_TAG, LIST_TAG, NULL_CHARACTER, STOP_FLAG};

/// The 8x8 inter-atom spacing table (tex.web 764).
const MATH_SPACING: &[u8] = b"0234000122*4000133**3**344*0400400*000000234000111*1111112341011";

#[derive(PartialEq, Clone, Copy)]
enum Action {
    Noad,
    Node,
    Check,
    Nucleus,
}

fn noad_at(mlist: &mut [MItem], i: usize) -> &mut Noad {
    mlist[i].noad_mut().expect("a noad")
}

impl Typesetter<'_> {
    // --- clean_box and fetch (tex.web 720-724) --------------------------------
    pub fn clean_box(&mut self, p: &mut Field, s: i64) -> Result<BoxNode> {
        let q = match p.math_type {
            MATH_CHAR => {
                let mut n = new_noad(ORD_NOAD, p.tag.or(self.cur_tag));
                n.nucleus = p.clone();
                let mut mlist = vec![MItem::Noad(Box::new(n))];
                self.sub_hlist(&mut mlist, s)?
            }
            SUB_BOX => vec![Node::Box(
                (**p.boxed.as_ref().ok_or("empty box field")?).clone(),
            )],
            SUB_MLIST => self.sub_hlist(p.list.as_mut().ok_or("empty list field")?, s)?,
            _ => vec![Node::Box(new_null_box(self.cur_tag))],
        };
        let reuse = q.len() == 1 && matches!(&q[0], Node::Box(b) if b.shift == 0);
        let mut x = if reuse {
            match q.into_iter().next() {
                Some(Node::Box(b)) => b,
                _ => unreachable!(),
            }
        } else {
            hpack_natural(q, self.cur_tag)
        };
        // Simplify a trivial box (tex.web 721): drop an unneeded italic correction kern but keep the box width.
        if x.list.len() == 2 && x.list[0].is_char() && x.list[1].type_code() == KERN_NODE {
            x.list.truncate(1);
        }
        if p.first.is_some() && x.first_tag.is_none() {
            x.first_tag = p.first;
        }
        // the scale of the field's slot, also when it is empty (a script just opened)
        if p.first.is_some() {
            self.note_scale(p.first, s);
        }
        Ok(x)
    }

    /// A sub-list typeset in style `s`, the current style and tag restored after it.
    fn sub_hlist(&mut self, mlist: &mut Vec<MItem>, s: i64) -> Result<Vec<Node>> {
        let save_style = self.cur_style;
        let save_tag = self.cur_tag;
        let q = self.mlist_to_hlist(mlist, s, false)?;
        self.cur_tag = save_tag;
        self.cur_style = save_style;
        self.set_size()?;
        Ok(q)
    }

    fn fetch(&mut self, a: &mut Field) {
        self.cur_c = a.ch;
        self.cur_f = (self.env.fam_fnt)(a.fam, self.cur_size);
        let Some(f) = self.cur_f.clone() else {
            self.cur_i = NULL_CHARACTER;
            a.math_type = EMPTY;
            return;
        };
        self.cur_i = f.char_info(self.cur_c);
        if !self.cur_i.exists {
            if let Some(warn) = &self.env.char_warning {
                warn(&f, self.cur_c);
            }
            a.math_type = EMPTY;
            self.cur_i = NULL_CHARACTER;
        }
    }

    // --- mlist_to_hlist (tex.web 726-767) -------------------------------------
    pub fn mlist_to_hlist(
        &mut self,
        mlist: &mut Vec<MItem>,
        style: i64,
        penalties: bool,
    ) -> Result<Vec<Node>> {
        self.cur_style = style;
        self.mlist_penalties = penalties;
        let mut r: Option<usize> = None;
        let mut r_type = OP_NOAD;
        let (mut max_h, mut max_d) = (0, 0);
        self.set_size()?;
        let mut i = 0;
        while i < mlist.len() {
            let mut delta;
            let mut action = Action::Nucleus;
            if let MItem::Noad(q) = &mlist[i] {
                self.cur_tag = q.tag;
                if q.tag.is_some() {
                    self.note_scale(q.tag, self.cur_style);
                }
            }
            loop {
                delta = 0;
                let code = mlist[i].type_code();
                match code {
                    BIN_NOAD => {
                        if matches!(
                            r_type,
                            BIN_NOAD | OP_NOAD | REL_NOAD | OPEN_NOAD | PUNCT_NOAD | LEFT_NOAD
                        ) {
                            noad_at(mlist, i).kind = ORD_NOAD;
                            continue;
                        }
                    }
                    REL_NOAD | CLOSE_NOAD | PUNCT_NOAD | RIGHT_NOAD => {
                        if r_type == BIN_NOAD && !self.env.editor_bin_spacing {
                            if let Some(r) = r {
                                noad_at(mlist, r).kind = ORD_NOAD;
                            }
                        }
                        if code == RIGHT_NOAD {
                            action = Action::Noad;
                        }
                    }
                    LEFT_NOAD => action = Action::Noad,
                    FRACTION_NOAD => {
                        self.make_fraction(noad_at(mlist, i))?;
                        action = Action::Check;
                    }
                    OP_NOAD => {
                        let q = noad_at(mlist, i);
                        delta = self.make_op(q)?;
                        if q.subtype == LIMITS {
                            action = Action::Check;
                        }
                    }
                    ORD_NOAD => self.make_ord(mlist, i)?,
                    OPEN_NOAD | INNER_NOAD => {}
                    RADICAL_NOAD => self.make_radical(noad_at(mlist, i))?,
                    OVER_NOAD => self.make_over(noad_at(mlist, i))?,
                    UNDER_NOAD => self.make_under(noad_at(mlist, i))?,
                    ACCENT_NOAD => self.make_math_accent(noad_at(mlist, i))?,
                    VCENTER_NOAD => self.make_vcenter(noad_at(mlist, i))?,
                    STYLE_NODE => {
                        if let MItem::Style { style, .. } = &mlist[i] {
                            self.cur_style = *style;
                        }
                        self.set_size()?;
                        action = Action::Node;
                    }
                    CHOICE_NODE => {
                        let MItem::Choice(c) = std::mem::replace(
                            &mut mlist[i],
                            MItem::Style {
                                style: self.cur_style,
                                tag: None,
                            },
                        ) else {
                            unreachable!()
                        };
                        let c = *c;
                        let p = match div(self.cur_style, 2) {
                            0 => c.display,
                            1 => c.text,
                            2 => c.script,
                            _ => c.script_script,
                        };
                        mlist[i] = MItem::Style {
                            style: self.cur_style,
                            tag: c.tag,
                        };
                        mlist.splice(i + 1..i + 1, p);
                        action = Action::Node;
                    }
                    3 | 4 | 5 | 7 | 8 | PENALTY_NODE => action = Action::Node,
                    RULE_NODE => {
                        if let MItem::Node(Node::Rule(rule)) = &mlist[i] {
                            if rule.height > max_h {
                                max_h = rule.height;
                            }
                            if rule.depth > max_d {
                                max_d = rule.depth;
                            }
                        }
                        action = Action::Node;
                    }
                    GLUE_NODE => {
                        let mut drop_next = false;
                        if let MItem::Node(Node::Glue(g)) = &mut mlist[i] {
                            if g.subtype == MU_GLUE {
                                g.spec = self.math_glue(&g.spec, self.cur_mu);
                                g.subtype = NORMAL;
                            } else if self.cur_size != TEXT_SIZE && g.subtype == COND_MATH_GLUE {
                                drop_next = true;
                            }
                        }
                        if drop_next
                            && mlist
                                .get(i + 1)
                                .is_some_and(|p| matches!(p.type_code(), GLUE_NODE | KERN_NODE))
                        {
                            mlist.remove(i + 1);
                        }
                        action = Action::Node;
                    }
                    KERN_NODE => {
                        if let MItem::Node(Node::Kern(k)) = &mut mlist[i] {
                            self.math_kern(k, self.cur_mu);
                        }
                        action = Action::Node;
                    }
                    other => return Err(format!("confusion: mlist1 (type {other})")),
                }
                break;
            }

            if action == Action::Nucleus {
                // tex.web 754: convert nucleus(q) to an hlist and attach scripts
                let n = noad_at(mlist, i);
                let p: Vec<Node> = match n.nucleus.math_type {
                    MATH_CHAR | MATH_TEXT_CHAR => {
                        self.fetch(&mut n.nucleus);
                        if self.cur_i.exists {
                            let f = self.cur_f.clone().expect("fetched font");
                            let tag = n.nucleus.tag.or(self.cur_tag);
                            delta = f.char_italic(&self.cur_i);
                            let mut p = vec![new_character(f.clone(), self.cur_c, tag)];
                            if n.nucleus.math_type == MATH_TEXT_CHAR && f.space() != 0 {
                                delta = 0;
                            }
                            if n.sub.math_type == EMPTY && delta != 0 {
                                p.push(Node::Kern(KernNode {
                                    width: delta,
                                    subtype: NORMAL,
                                    tag,
                                    italic: true,
                                }));
                                delta = 0;
                            }
                            p
                        } else {
                            Vec::new()
                        }
                    }
                    EMPTY => Vec::new(),
                    SUB_BOX => vec![Node::Box(
                        (**n.nucleus.boxed.as_ref().ok_or("empty box field")?).clone(),
                    )],
                    SUB_MLIST => {
                        let first = n.nucleus.first;
                        let hl = self.sub_hlist(
                            n.nucleus.list.as_mut().ok_or("empty list field")?,
                            self.cur_style,
                        )?;
                        let mut b = hpack_natural(hl, self.cur_tag);
                        if first.is_some() {
                            b.first_tag = first;
                        }
                        vec![Node::Box(b)]
                    }
                    _ => return Err("confusion: mlist2".into()),
                };
                n.new_hlist = Some(p);
                if n.sub.math_type != EMPTY || n.sup.math_type != EMPTY {
                    self.make_scripts(n, delta)?;
                }
                action = Action::Check;
            }

            if action == Action::Check {
                let n = noad_at(mlist, i);
                let (h, d) = hlist_extent(n.new_hlist.as_deref().unwrap_or(&[]));
                if h > max_h {
                    max_h = h;
                }
                if d > max_d {
                    max_d = d;
                }
                action = Action::Noad;
            }
            if action == Action::Noad {
                r = Some(i);
                r_type = mlist[i].type_code();
                if r_type == RIGHT_NOAD {
                    // e-TeX: after \middle the list continues as after a \left
                    r_type = LEFT_NOAD;
                    self.cur_style = style;
                    self.set_size()?;
                }
            }
            i += 1;
        }
        if r_type == BIN_NOAD && !self.env.editor_bin_spacing {
            if let Some(r) = r {
                noad_at(mlist, r).kind = ORD_NOAD;
            }
        }

        // Second pass (tex.web 760-767)
        let mut out: Vec<Node> = Vec::new();
        let mut r_type: u8 = 0;
        self.cur_style = style;
        self.set_size()?;
        for k in 0..mlist.len() {
            let code = mlist[k].type_code();
            let mut t = ORD_NOAD;
            let mut pen = INF_PENALTY;
            match code {
                OP_NOAD | OPEN_NOAD | CLOSE_NOAD | PUNCT_NOAD | INNER_NOAD => t = code,
                BIN_NOAD => {
                    t = BIN_NOAD;
                    pen = self.env.bin_op_penalty;
                }
                REL_NOAD => {
                    t = REL_NOAD;
                    pen = self.env.rel_penalty;
                }
                ORD_NOAD | VCENTER_NOAD | OVER_NOAD | UNDER_NOAD | RADICAL_NOAD | ACCENT_NOAD
                | FRACTION_NOAD => {}
                LEFT_NOAD | RIGHT_NOAD => {
                    t = self.make_left_right(noad_at(mlist, k), style, max_d, max_h)?
                }
                STYLE_NODE => {
                    if let MItem::Style { style, .. } = &mlist[k] {
                        self.cur_style = *style;
                    }
                    self.set_size()?;
                    continue;
                }
                3 | 4 | 5 | 7 | 8 | PENALTY_NODE | RULE_NODE | GLUE_NODE | KERN_NODE => {
                    if let MItem::Node(node) = &mlist[k] {
                        out.push(node.clone());
                    }
                    continue;
                }
                other => return Err(format!("confusion: mlist3 (type {other})")),
            }
            if r_type > 0 {
                let digit = MATH_SPACING[((r_type - ORD_NOAD) * 8 + (t - ORD_NOAD)) as usize];
                let x = match digit {
                    b'0' => 0,
                    b'1' => {
                        if self.cur_style < SCRIPT_STYLE {
                            THIN_MU_SKIP_CODE
                        } else {
                            0
                        }
                    }
                    b'2' => THIN_MU_SKIP_CODE,
                    b'3' => {
                        if self.cur_style < SCRIPT_STYLE {
                            MED_MU_SKIP_CODE
                        } else {
                            0
                        }
                    }
                    b'4' => {
                        if self.cur_style < SCRIPT_STYLE {
                            THICK_MU_SKIP_CODE
                        } else {
                            0
                        }
                    }
                    // a Bin before a Rel, Close or Punct, kept a Bin in editor layouts
                    b'*' if self.env.editor_bin_spacing && r_type == BIN_NOAD => 0,
                    _ => return Err("confusion: mlist4".into()),
                };
                if x != 0 {
                    let spec = match x {
                        THIN_MU_SKIP_CODE => self.env.thin_mu_skip,
                        MED_MU_SKIP_CODE => self.env.med_mu_skip,
                        _ => self.env.thick_mu_skip,
                    };
                    let mut z = new_glue(self.math_glue(&spec, self.cur_mu), None);
                    z.subtype = x + 1;
                    out.push(Node::Glue(z));
                }
            }
            let n = noad_at(mlist, k);
            if let Some(h) = &n.new_hlist {
                out.extend(h.iter().cloned());
            }
            let tag = n.tag;
            if penalties && k + 1 < mlist.len() && pen < INF_PENALTY {
                let next = mlist[k + 1].type_code();
                if next != PENALTY_NODE && next != REL_NOAD {
                    out.push(new_penalty(pen, tag));
                }
            }
            if code == RIGHT_NOAD {
                t = OPEN_NOAD; // e-TeX \middle
            }
            r_type = t;
        }
        Ok(out)
    }

    // --- the make_* procedures (tex.web 734-762) -----------------------------
    fn make_over(&mut self, q: &mut Noad) -> Result<()> {
        let x = self.clean_box(&mut q.nucleus, cramped_style(self.cur_style))?;
        let t = self.default_rule_thickness()?;
        q.nucleus = box_field(self.overbar(x, 3 * t, t)?);
        Ok(())
    }

    fn make_under(&mut self, q: &mut Noad) -> Result<()> {
        let x = self.clean_box(&mut q.nucleus, self.cur_style)?;
        let t = self.default_rule_thickness()?;
        let x_height = x.height;
        let p = new_kern(3 * t, self.cur_tag);
        let mut y = vpack(
            vec![Node::Box(x), p, Node::Rule(self.fraction_rule(t))],
            self.cur_tag,
        )?;
        let delta = y.height + y.depth + t;
        y.height = x_height;
        y.depth = delta - y.height;
        q.nucleus = box_field(y);
        Ok(())
    }

    fn make_vcenter(&mut self, q: &mut Noad) -> Result<()> {
        let axis = self.axis_height(self.cur_size)?;
        let v = q.nucleus.boxed.as_mut().ok_or("confusion: vcenter")?;
        if !v.vertical {
            return Err("confusion: vcenter".into());
        }
        let delta = v.height + v.depth;
        v.height = axis + half(delta);
        v.depth = delta - v.height;
        Ok(())
    }

    fn make_radical(&mut self, q: &mut Noad) -> Result<()> {
        let mut x = self.clean_box(&mut q.nucleus, cramped_style(self.cur_style))?;
        x.role = x.role.or(Some("radicand"));
        let t = self.default_rule_thickness()?;
        let mut clr = if self.cur_style < TEXT_STYLE {
            t + div(self.math_x_height(self.cur_size)?.abs(), 4)
        } else {
            t + div(t.abs(), 4)
        };
        if let Some(gap) = self.env.radical_gap {
            clr = crate::spacing::scale_permille(clr, gap);
        }
        let mut y = self.var_delimiter(
            &q.left_delim.unwrap_or(NULL_DELIMITER),
            self.cur_size,
            x.height + x.depth + clr + t,
        )?;
        y.role = Some("radical-sign");
        let delta = y.depth - (x.height + x.depth + clr);
        if delta > 0 {
            clr += half(delta);
        }
        y.shift = -(x.height + clr);
        let y_height = y.height;
        let bar = self.overbar(x, clr, y_height)?;
        q.nucleus = box_field(hpack_natural(
            vec![Node::Box(y), Node::Box(bar)],
            self.cur_tag,
        ));
        Ok(())
    }

    fn make_math_accent(&mut self, q: &mut Noad) -> Result<()> {
        let Some(accent) = q.accent_chr.as_mut() else {
            return Ok(());
        };
        self.fetch(accent);
        if !self.cur_i.exists {
            return Ok(());
        }
        let mut i = self.cur_i;
        let mut c = self.cur_c;
        let f = self.cur_f.clone().expect("fetched font");
        // Compute the amount of skew (tex.web 741)
        let mut s = 0;
        if q.nucleus.math_type == MATH_CHAR {
            self.fetch(&mut q.nucleus);
            if self.cur_i.tag == LIG_TAG {
                let cf = self.cur_f.clone().expect("fetched font");
                let mut a = cf.lig_kern_start(&self.cur_i);
                let mut k = cf.lig_kern[a];
                if k.skip > STOP_FLAG {
                    a = cf.lig_kern_restart(&k);
                    k = cf.lig_kern[a];
                }
                loop {
                    if k.next == cf.skew_char {
                        if k.op >= KERN_FLAG && k.skip <= STOP_FLAG {
                            s = cf.char_kern(&k);
                        }
                        break;
                    }
                    if k.skip >= STOP_FLAG {
                        break;
                    }
                    a += k.skip as usize + 1;
                    k = cf.lig_kern[a];
                }
            }
        }
        let mut x = self.clean_box(&mut q.nucleus, cramped_style(self.cur_style))?;
        let w = x.width;
        let mut h = x.height;
        // Switch to a larger accent if available and appropriate (tex.web 740)
        loop {
            if i.tag != LIST_TAG {
                break;
            }
            let yc = i.rem;
            i = f.char_info(yc);
            if !i.exists || f.char_width(&i) > w {
                break;
            }
            c = yc;
        }
        let mut delta = if h < f.x_height() { h } else { f.x_height() };
        if (q.sup.math_type != EMPTY || q.sub.math_type != EMPTY)
            && q.nucleus.math_type == MATH_CHAR
        {
            // Swap the subscript and superscript into box x (tex.web 742)
            let mut xn = new_noad(ORD_NOAD, self.cur_tag);
            xn.nucleus = std::mem::take(&mut q.nucleus);
            xn.sup = std::mem::take(&mut q.sup);
            xn.sub = std::mem::take(&mut q.sub);
            q.nucleus = mlist_field(vec![MItem::Noad(Box::new(xn))]);
            x = self.clean_box(&mut q.nucleus, self.cur_style)?;
            delta = delta + x.height - h;
            h = x.height;
        }
        let mut y = self.char_box(&f, c);
        y.role = Some("accent");
        y.shift = s + half(w - y.width);
        y.width = 0;
        let p = new_kern(-delta, self.cur_tag);
        let x_width = x.width;
        let mut y = vpack(vec![Node::Box(y), p, Node::Box(x)], self.cur_tag)?;
        y.width = x_width;
        if y.height < h {
            y.list.insert(0, new_kern(h - y.height, self.cur_tag));
            y.height = h;
        }
        q.nucleus = box_field(y);
        Ok(())
    }

    fn make_fraction(&mut self, q: &mut Noad) -> Result<()> {
        if q.thickness.is_none_or(|t| t == DEFAULT_CODE) {
            q.thickness = Some(self.default_rule_thickness()?);
        }
        let thickness = q.thickness.unwrap_or(0);
        let mut num = q.num.take().unwrap_or_default();
        let mut den = q.den.take().unwrap_or_default();
        let x = self.clean_box(&mut num, num_style(self.cur_style));
        let z = self.clean_box(&mut den, denom_style(self.cur_style));
        q.num = Some(num);
        q.den = Some(den);
        let (mut x, mut z) = (x?, z?);
        x.role = x.role.or(Some("numerator"));
        z.role = z.role.or(Some("denominator"));
        if x.width < z.width {
            x = self.rebox(x, z.width);
        } else {
            z = self.rebox(z, x.width);
        }
        let (mut shift_up, mut shift_down);
        if self.cur_style < TEXT_STYLE {
            shift_up = self.num1(self.cur_size)?;
            shift_down = self.denom1(self.cur_size)?;
        } else {
            shift_down = self.denom2(self.cur_size)?;
            shift_up = if thickness != 0 {
                self.num2(self.cur_size)?
            } else {
                self.num3(self.cur_size)?
            };
        }
        let axis = self.axis_height(self.cur_size)?;
        let t = self.default_rule_thickness()?;
        let delta;
        if thickness == 0 {
            let clr = if self.cur_style < TEXT_STYLE {
                7 * t
            } else {
                3 * t
            };
            delta = half(clr - ((shift_up - x.depth) - (z.height - shift_down)));
            if delta > 0 {
                shift_up += delta;
                shift_down += delta;
            }
        } else {
            let clr = if self.cur_style < TEXT_STYLE {
                3 * thickness
            } else {
                thickness
            };
            delta = half(thickness);
            let delta1 = clr - ((shift_up - x.depth) - (axis + delta));
            let delta2 = clr - ((axis - delta) - (z.height - shift_down));
            if delta1 > 0 {
                shift_up += delta1;
            }
            if delta2 > 0 {
                shift_down += delta2;
            }
        }
        let mut v = new_null_box(self.cur_tag);
        v.vertical = true;
        v.height = shift_up + x.height;
        v.depth = z.depth + shift_down;
        v.width = x.width;
        if thickness == 0 {
            let k = (shift_up - x.depth) - (z.height - shift_down);
            v.list = vec![Node::Box(x), new_kern(k, self.cur_tag), Node::Box(z)];
        } else {
            let k1 = (shift_up - x.depth) - (axis + delta);
            let k2 = (axis - delta) - (z.height - shift_down);
            let y = self.fraction_rule(thickness);
            v.list = vec![
                Node::Box(x),
                new_kern(k1, self.cur_tag),
                Node::Rule(y),
                new_kern(k2, self.cur_tag),
                Node::Box(z),
            ];
        }
        let size = if self.cur_style < TEXT_STYLE {
            self.delim1(self.cur_size)?
        } else {
            self.delim2(self.cur_size)?
        };
        let xd =
            self.var_delimiter(&q.left_delim.unwrap_or(NULL_DELIMITER), self.cur_size, size)?;
        let zd = self.var_delimiter(
            &q.right_delim.unwrap_or(NULL_DELIMITER),
            self.cur_size,
            size,
        )?;
        q.new_hlist = Some(vec![Node::Box(hpack_natural(
            vec![Node::Box(xd), Node::Box(v), Node::Box(zd)],
            self.cur_tag,
        ))]);
        Ok(())
    }

    fn make_op(&mut self, q: &mut Noad) -> Result<i64> {
        let delta;
        if q.subtype == NORMAL && self.cur_style < TEXT_STYLE {
            q.subtype = LIMITS;
        }
        if q.nucleus.math_type == MATH_CHAR {
            self.fetch(&mut q.nucleus);
            if self.cur_style < TEXT_STYLE && self.cur_i.tag == LIST_TAG {
                let c = self.cur_i.rem;
                if let Some(f) = &self.cur_f {
                    let i = f.char_info(c);
                    if i.exists {
                        self.cur_c = c;
                        self.cur_i = i;
                        q.nucleus.ch = c;
                    }
                }
            }
            delta = self
                .cur_f
                .as_ref()
                .map_or(0, |f| f.char_italic(&self.cur_i));
            let mut x = self.clean_box(&mut q.nucleus, self.cur_style)?;
            if q.sub.math_type != EMPTY && q.subtype != LIMITS {
                x.width -= delta;
            }
            x.shift = half(x.height - x.depth) - self.axis_height(self.cur_size)?;
            q.nucleus = box_field(x);
        } else if let Some(em) = q.italic_em.filter(|e| *e != 0.0 && !e.is_nan()) {
            // a box standing for a character: placed as drawn (no centring on the axis)
            delta = js_round(em * self.math_quad(self.cur_size)? as f64);
            let x = self.clean_box(&mut q.nucleus, self.cur_style)?;
            // as width(x) := width(x) - delta for a character, but the box keeps its size (its artwork is painted
            // into it): a kern takes the delta back
            let b = if q.sub.math_type != EMPTY && q.subtype != LIMITS {
                hpack_natural(
                    vec![Node::Box(x), new_kern(-delta, self.cur_tag)],
                    self.cur_tag,
                )
            } else {
                x
            };
            q.nucleus = box_field(b);
        } else {
            delta = 0;
        }
        if q.subtype == LIMITS {
            let x = self.clean_box(&mut q.sup, sup_style(self.cur_style))?;
            let y = self.clean_box(&mut q.nucleus, self.cur_style)?;
            let z = self.clean_box(&mut q.sub, sub_style(self.cur_style))?;
            let (mut x, mut z) = (x, z);
            x.role = x.role.or(Some("upper-limit"));
            z.role = z.role.or(Some("lower-limit"));
            let mut v = new_null_box(self.cur_tag);
            v.vertical = true;
            v.width = y.width.max(x.width).max(z.width);
            let mut x = self.rebox(x, v.width);
            let y = self.rebox(y, v.width);
            let mut z = self.rebox(z, v.width);
            x.shift = half(delta);
            z.shift = -x.shift;
            v.height = y.height;
            v.depth = y.depth;
            if q.sup.math_type == EMPTY {
                v.list = vec![Node::Box(y)];
            } else {
                let mut shift_up = self.big_op_spacing3()? - x.depth;
                if shift_up < self.big_op_spacing1()? {
                    shift_up = self.big_op_spacing1()?;
                }
                let s5 = self.big_op_spacing5()?;
                v.height = v.height + s5 + x.height + x.depth + shift_up;
                v.list = vec![
                    new_kern(s5, self.cur_tag),
                    Node::Box(x),
                    new_kern(shift_up, self.cur_tag),
                    Node::Box(y),
                ];
            }
            if q.sub.math_type != EMPTY {
                let mut shift_down = self.big_op_spacing4()? - z.height;
                if shift_down < self.big_op_spacing2()? {
                    shift_down = self.big_op_spacing2()?;
                }
                let s5 = self.big_op_spacing5()?;
                v.depth = v.depth + s5 + z.height + z.depth + shift_down;
                v.list.push(new_kern(shift_down, self.cur_tag));
                v.list.push(Node::Box(z));
                v.list.push(new_kern(s5, self.cur_tag));
            }
            q.new_hlist = Some(vec![Node::Box(v)]);
        }
        Ok(delta)
    }

    fn make_ord(&mut self, mlist: &mut Vec<MItem>, i: usize) -> Result<()> {
        'restart: loop {
            {
                let q = noad_at(mlist, i);
                if q.sub.math_type != EMPTY
                    || q.sup.math_type != EMPTY
                    || q.nucleus.math_type != MATH_CHAR
                {
                    return Ok(());
                }
            }
            let q_fam = noad_at(mlist, i).nucleus.fam;
            let Some(p) = mlist.get(i + 1).and_then(MItem::noad) else {
                return Ok(());
            };
            if p.kind < ORD_NOAD
                || p.kind > PUNCT_NOAD
                || p.nucleus.math_type != MATH_CHAR
                || p.nucleus.fam != q_fam
            {
                return Ok(());
            }
            let p_char = p.nucleus.ch;
            let q_tag;
            {
                let q = noad_at(mlist, i);
                q_tag = q.tag;
                q.nucleus.math_type = MATH_TEXT_CHAR;
                self.fetch(&mut q.nucleus);
            }
            if self.cur_i.tag != LIG_TAG {
                return Ok(());
            }
            let f = self.cur_f.clone().expect("fetched font");
            let mut a = f.lig_kern_start(&self.cur_i);
            self.cur_c = p_char;
            let mut k = f.lig_kern[a];
            if k.skip > STOP_FLAG {
                a = f.lig_kern_restart(&k);
                k = f.lig_kern[a];
            }
            loop {
                if k.next == self.cur_c && k.skip <= STOP_FLAG {
                    if k.op >= KERN_FLAG {
                        mlist.insert(i + 1, MItem::Node(new_kern(f.char_kern(&k), q_tag)));
                        return Ok(());
                    }
                    match k.op {
                        1 | 5 => noad_at(mlist, i).nucleus.ch = k.rem,
                        2 | 6 => noad_at(mlist, i + 1).nucleus.ch = k.rem,
                        3 | 7 | 11 => {
                            let mut r = new_noad(ORD_NOAD, q_tag);
                            r.nucleus = Field {
                                math_type: if k.op < 11 { MATH_CHAR } else { MATH_TEXT_CHAR },
                                fam: q_fam,
                                ch: k.rem,
                                ..Field::default()
                            };
                            mlist.insert(i + 1, MItem::Noad(Box::new(r)));
                        }
                        _ => {
                            let MItem::Noad(p) = mlist.remove(i + 1) else {
                                unreachable!()
                            };
                            let q = noad_at(mlist, i);
                            q.nucleus.ch = k.rem;
                            q.sub = p.sub;
                            q.sup = p.sup;
                        }
                    }
                    if k.op > 3 {
                        return Ok(());
                    }
                    noad_at(mlist, i).nucleus.math_type = MATH_CHAR;
                    continue 'restart;
                }
                if k.skip >= STOP_FLAG {
                    return Ok(());
                }
                a += k.skip as usize + 1;
                k = f.lig_kern[a];
            }
        }
    }

    fn make_scripts(&mut self, q: &mut Noad, delta: i64) -> Result<()> {
        let save_tag = self.cur_tag;
        if q.script_tag.is_some() {
            self.cur_tag = q.script_tag;
        }
        let result = self.make_scripts_inner(q, delta);
        self.cur_tag = save_tag;
        result
    }

    fn make_scripts_inner(&mut self, q: &mut Noad, delta: i64) -> Result<()> {
        let p = q.new_hlist.as_deref().unwrap_or(&[]);
        let (mut shift_up, mut shift_down);
        if !p.is_empty() && p[0].is_char() {
            shift_up = 0;
            shift_down = 0;
        } else {
            let (h, d) = hlist_extent(p);
            let t = if self.cur_style < SCRIPT_STYLE {
                SCRIPT_SIZE
            } else {
                SCRIPT_SCRIPT_SIZE
            };
            shift_up = h - self.sup_drop(t)?;
            shift_down = d + self.sub_drop(t)?;
        }
        let x_height = self.math_x_height(self.cur_size)?;
        let mut x: BoxNode;
        let mut clr;
        if q.sup.math_type == EMPTY {
            x = self.clean_box(&mut q.sub, sub_style(self.cur_style))?;
            x.role = x.role.or(Some("subscript"));
            if q.script_tag.is_some() {
                x.tag = q.script_tag;
            }
            x.width += self.env.script_space;
            let sub1 = self.sub1(self.cur_size)?;
            if shift_down < sub1 {
                shift_down = sub1;
            }
            clr = x.height - div((x_height * 4).abs(), 5);
            if shift_down < clr {
                shift_down = clr;
            }
            x.shift = shift_down;
        } else {
            x = self.clean_box(&mut q.sup, sup_style(self.cur_style))?;
            x.role = x.role.or(Some("superscript"));
            if q.script_tag.is_some() {
                x.tag = q.script_tag;
            }
            x.width += self.env.script_space;
            clr = if self.cur_style % 2 == 1 {
                self.sup3(self.cur_size)?
            } else if self.cur_style < TEXT_STYLE {
                self.sup1(self.cur_size)?
            } else {
                self.sup2(self.cur_size)?
            };
            if shift_up < clr {
                shift_up = clr;
            }
            clr = x.depth + div(x_height.abs(), 4);
            if shift_up < clr {
                shift_up = clr;
            }
            if q.sub.math_type == EMPTY {
                x.shift = -shift_up;
            } else {
                let mut y = self.clean_box(&mut q.sub, sub_style(self.cur_style))?;
                y.role = y.role.or(Some("subscript"));
                if q.script_tag.is_some() {
                    y.tag = q.script_tag;
                }
                y.width += self.env.script_space;
                let sub2 = self.sub2(self.cur_size)?;
                if shift_down < sub2 {
                    shift_down = sub2;
                }
                clr = 4 * self.default_rule_thickness()?
                    - ((shift_up - x.depth) - (y.height - shift_down));
                if clr > 0 {
                    shift_down += clr;
                    clr = div((x_height * 4).abs(), 5) - (shift_up - x.depth);
                    if clr > 0 {
                        shift_up += clr;
                        shift_down -= clr;
                    }
                }
                x.shift = delta;
                let k = new_kern((shift_up - x.depth) - (y.height - shift_down), self.cur_tag);
                x = vpack(vec![Node::Box(x), k, Node::Box(y)], self.cur_tag)?;
                x.shift = shift_down;
            }
        }
        q.new_hlist.get_or_insert_with(Vec::new).push(Node::Box(x));
        Ok(())
    }

    fn make_left_right(&mut self, q: &mut Noad, style: i64, max_d: i64, max_h: i64) -> Result<u8> {
        self.cur_style = style; // e-TeX
        self.set_size()?;
        let mut delta2 = max_d + self.axis_height(self.cur_size)?;
        let mut delta1 = max_h + max_d - delta2;
        if delta2 > delta1 {
            delta1 = delta2;
        }
        let mut delta = div(delta1, 500) * self.env.delimiter_factor;
        delta2 = delta1 + delta1 - self.env.delimiter_shortfall;
        if delta < delta2 {
            delta = delta2;
        }
        q.new_hlist = Some(vec![Node::Box(self.var_delimiter(
            &q.delim.unwrap_or(NULL_DELIMITER),
            self.cur_size,
            delta,
        )?)]);
        Ok(q.kind - (LEFT_NOAD - OPEN_NOAD))
    }
}
