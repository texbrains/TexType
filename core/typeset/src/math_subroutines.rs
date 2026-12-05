//! TeX's subroutines for math mode (tex.web part 35, 699-718): font parameters, the small box constructors,
//! delimiters built to a size, and glue and kerns in math units. The math typesetter (mlist.rs, part 36) is built on
//! them.

use crate::arith::{div, half, nx_plus_y, remainder, x_over_n, xn_over_d};
use crate::noads::{Delimiter, SCRIPT_STYLE, TEXT_SIZE, TEXT_STYLE};
use crate::nodes::{
    new_character, new_glue, new_kern, new_null_box, new_rule, BoxNode, GlueSpec, KernNode, Node,
    RuleNode, Tag, EXPLICIT, MU_GLUE, SS_GLUE,
};
use crate::pack::{hpack, hpack_natural, vpack, EXACTLY};
use crate::spacing::scale_permille;
use crate::tfm::{CharInfo, Font, TexFont, EXT_TAG, LIST_TAG, NULL_CHARACTER};
use std::cell::RefCell;
use std::collections::HashMap;

pub type Result<T> = std::result::Result<T, String>;

/// fam_fnt(fam, size code): the font of a family at a size.
pub type FamFnt = Box<dyn Fn(i64, i64) -> Option<Font>>;
/// Told of a character its font does not have.
pub type CharWarning = Box<dyn Fn(&TexFont, i64)>;

/// Everything the math typesetter needs from its surroundings.
pub struct MathEnv {
    /// fam_fnt(fam + size): the font for a family at size code 0/16/32.
    pub fam_fnt: FamFnt,
    pub null_delimiter_space: i64,
    pub script_space: i64,
    pub delimiter_factor: i64,
    pub delimiter_shortfall: i64,
    pub thin_mu_skip: GlueSpec,
    pub med_mu_skip: GlueSpec,
    pub thick_mu_skip: GlueSpec,
    pub bin_op_penalty: i64,
    pub rel_penalty: i64,
    /// Called for a character that does not exist in its font (char_warning).
    pub char_warning: Option<CharWarning>,
    /// Editor layouts: a Bin atom becomes Ord only through what precedes it (tex.web 729, a leading minus). TeX also
    /// makes it Ord at the end of a list and before a Rel, Close, Punct or \right (tex.web 728-729), so an operator
    /// just typed would move once the next atom is typed after it.
    pub editor_bin_spacing: bool,
    /// Editor layouts: filled with the font scale each atom is set at (1 text, 0.7 script, 0.5 script's script).
    pub atom_scales: RefCell<Option<HashMap<u32, f64>>>,
    /// The user's spacing adjustments (spacing.rs): per-mille factors of the symbol font's (family 2) and extension
    /// font's (family 3) \fontdimen values by number, and of the radical clearance. Empty: as LaTeX.
    pub sy_scale: HashMap<i64, i64>,
    pub ex_scale: HashMap<i64, i64>,
    pub radical_gap: Option<i64>,
}

/// The state of the math typesetter (TeX's cur_style, cur_size, cur_mu, cur_f, cur_c, cur_i).
pub struct Typesetter<'e> {
    pub env: &'e MathEnv,
    pub cur_style: i64,
    pub cur_size: i64,
    pub cur_mu: i64,
    pub mlist_penalties: bool,
    pub(crate) cur_f: Option<Font>,
    pub(crate) cur_c: i64,
    pub(crate) cur_i: CharInfo,
    /// tag given to nodes created while translating the current noad
    pub(crate) cur_tag: Tag,
}

impl<'e> Typesetter<'e> {
    pub fn new(env: &'e MathEnv) -> Self {
        Typesetter {
            env,
            cur_style: TEXT_STYLE,
            cur_size: TEXT_SIZE,
            cur_mu: 0,
            mlist_penalties: false,
            cur_f: None,
            cur_c: 0,
            cur_i: NULL_CHARACTER,
            cur_tag: None,
        }
    }

    // --- font parameters (tex.web 700-701) ---------------------------------
    pub(crate) fn mathsy(&self, k: i64, size: i64) -> Result<i64> {
        let f = (self.env.fam_fnt)(2, size).ok_or("math family 2 is undefined")?;
        Ok(match self.env.sy_scale.get(&k) {
            Some(&m) => scale_permille(f.param(k), m),
            None => f.param(k),
        })
    }
    pub(crate) fn math_x_height(&self, s: i64) -> Result<i64> {
        self.mathsy(5, s)
    }
    pub(crate) fn math_quad(&self, s: i64) -> Result<i64> {
        self.mathsy(6, s)
    }
    pub(crate) fn num1(&self, s: i64) -> Result<i64> {
        self.mathsy(8, s)
    }
    pub(crate) fn num2(&self, s: i64) -> Result<i64> {
        self.mathsy(9, s)
    }
    pub(crate) fn num3(&self, s: i64) -> Result<i64> {
        self.mathsy(10, s)
    }
    pub(crate) fn denom1(&self, s: i64) -> Result<i64> {
        self.mathsy(11, s)
    }
    pub(crate) fn denom2(&self, s: i64) -> Result<i64> {
        self.mathsy(12, s)
    }
    pub(crate) fn sup1(&self, s: i64) -> Result<i64> {
        self.mathsy(13, s)
    }
    pub(crate) fn sup2(&self, s: i64) -> Result<i64> {
        self.mathsy(14, s)
    }
    pub(crate) fn sup3(&self, s: i64) -> Result<i64> {
        self.mathsy(15, s)
    }
    pub(crate) fn sub1(&self, s: i64) -> Result<i64> {
        self.mathsy(16, s)
    }
    pub(crate) fn sub2(&self, s: i64) -> Result<i64> {
        self.mathsy(17, s)
    }
    pub(crate) fn sup_drop(&self, s: i64) -> Result<i64> {
        self.mathsy(18, s)
    }
    pub(crate) fn sub_drop(&self, s: i64) -> Result<i64> {
        self.mathsy(19, s)
    }
    pub(crate) fn delim1(&self, s: i64) -> Result<i64> {
        self.mathsy(20, s)
    }
    pub(crate) fn delim2(&self, s: i64) -> Result<i64> {
        self.mathsy(21, s)
    }
    pub(crate) fn axis_height(&self, s: i64) -> Result<i64> {
        self.mathsy(22, s)
    }

    pub(crate) fn mathex(&self, k: i64) -> Result<i64> {
        let f = (self.env.fam_fnt)(3, self.cur_size).ok_or("math family 3 is undefined")?;
        Ok(match self.env.ex_scale.get(&k) {
            Some(&m) => scale_permille(f.param(k), m),
            None => f.param(k),
        })
    }
    pub(crate) fn default_rule_thickness(&self) -> Result<i64> {
        self.mathex(8)
    }
    pub(crate) fn big_op_spacing1(&self) -> Result<i64> {
        self.mathex(9)
    }
    pub(crate) fn big_op_spacing2(&self) -> Result<i64> {
        self.mathex(10)
    }
    pub(crate) fn big_op_spacing3(&self) -> Result<i64> {
        self.mathex(11)
    }
    pub(crate) fn big_op_spacing4(&self) -> Result<i64> {
        self.mathex(12)
    }
    pub(crate) fn big_op_spacing5(&self) -> Result<i64> {
        self.mathex(13)
    }

    /// The font scale of a style's size against the text size (in the roman family).
    pub(crate) fn style_scale(&self, style: i64) -> f64 {
        let size = if style < SCRIPT_STYLE {
            TEXT_SIZE
        } else {
            16 * div(style - TEXT_STYLE, 2)
        };
        match (
            (self.env.fam_fnt)(0, size),
            (self.env.fam_fnt)(0, TEXT_SIZE),
        ) {
            (Some(f), Some(t)) => f.size as f64 / t.size as f64,
            _ => 1.0,
        }
    }

    pub(crate) fn note_scale(&self, tag: Tag, style: i64) {
        if let (Some(scales), Some(tag)) = (self.env.atom_scales.borrow_mut().as_mut(), tag) {
            scales.insert(tag, self.style_scale(style));
        }
    }

    /// tex.web 703: set cur_size and cur_mu from cur_style.
    pub(crate) fn set_size(&mut self) -> Result<()> {
        self.cur_size = if self.cur_style < SCRIPT_STYLE {
            TEXT_SIZE
        } else {
            16 * div(self.cur_style - TEXT_STYLE, 2)
        };
        self.cur_mu = x_over_n(self.math_quad(self.cur_size)?, 18);
        Ok(())
    }

    // --- small constructors (tex.web 704-705) --------------------------------
    pub(crate) fn fraction_rule(&self, t: i64) -> RuleNode {
        let mut p = new_rule(self.cur_tag);
        p.height = t;
        p.depth = 0;
        p
    }

    pub(crate) fn overbar(&self, b: BoxNode, k: i64, t: i64) -> Result<BoxNode> {
        vpack(
            vec![
                new_kern(t, self.cur_tag),
                Node::Rule(self.fraction_rule(t)),
                new_kern(k, self.cur_tag),
                Node::Box(b),
            ],
            self.cur_tag,
        )
    }

    // --- delimiters (tex.web 706-714) ----------------------------------------
    pub(crate) fn char_box(&self, f: &Font, c: i64) -> BoxNode {
        let q = f.char_info(c);
        let mut b = new_null_box(self.cur_tag);
        b.width = f.char_width(&q) + f.char_italic(&q);
        b.height = f.char_height(&q);
        b.depth = f.char_depth(&q);
        b.list = vec![new_character(f.clone(), c, self.cur_tag)];
        b
    }

    fn stack_into_box(&self, b: &mut BoxNode, f: &Font, c: i64) {
        let p = self.char_box(f, c);
        b.height = p.height;
        b.list.insert(0, Node::Box(p));
    }

    fn height_plus_depth(f: &Font, c: i64) -> i64 {
        let q = f.char_info(c);
        f.char_height(&q) + f.char_depth(&q)
    }

    pub fn var_delimiter(&self, d: &Delimiter, s: i64, v: i64) -> Result<BoxNode> {
        let mut f: Option<Font> = None;
        let mut c = 0;
        let mut w = 0;
        let mut large_attempt = false;
        let mut z = d.small_fam;
        let mut x = d.small_char;
        let mut q = NULL_CHARACTER;
        'found: loop {
            if z != 0 || x != 0 {
                let mut zz = z + s + 16;
                loop {
                    zz -= 16;
                    if let Some(g) = (self.env.fam_fnt)(z, zz - z) {
                        let mut y = x;
                        if y >= g.bc && y <= g.ec {
                            loop {
                                q = g.char_info(y);
                                if !q.exists {
                                    break;
                                }
                                if q.tag == EXT_TAG {
                                    f = Some(g.clone());
                                    c = y;
                                    break 'found;
                                }
                                let u = g.char_height(&q) + g.char_depth(&q);
                                if u > w {
                                    f = Some(g.clone());
                                    c = y;
                                    w = u;
                                    if u >= v {
                                        break 'found;
                                    }
                                }
                                if q.tag != LIST_TAG {
                                    break;
                                }
                                y = q.rem;
                            }
                        }
                    }
                    if zz - z < 16 {
                        break;
                    }
                }
            }
            if large_attempt {
                break 'found;
            }
            large_attempt = true;
            z = d.large_fam;
            x = d.large_char;
        }
        let mut b = match &f {
            Some(f) if q.tag == EXT_TAG => self.extensible(f, q.rem, v),
            Some(f) => self.char_box(f, c),
            None => {
                let mut b = new_null_box(self.cur_tag);
                b.width = self.env.null_delimiter_space;
                b
            }
        };
        b.shift = half(b.height - b.depth) - self.axis_height(s)?;
        Ok(b)
    }

    fn extensible(&self, f: &Font, rem: i64, v: i64) -> BoxNode {
        let mut b = new_null_box(self.cur_tag);
        b.vertical = true;
        let [top, mid, bot, rep] = f.exten[rem as usize];
        let u = Self::height_plus_depth(f, rep);
        let mut w = 0;
        let q = f.char_info(rep);
        b.width = f.char_width(&q) + f.char_italic(&q);
        if bot != 0 {
            w += Self::height_plus_depth(f, bot);
        }
        if mid != 0 {
            w += Self::height_plus_depth(f, mid);
        }
        if top != 0 {
            w += Self::height_plus_depth(f, top);
        }
        let mut n = 0;
        if u > 0 {
            while w < v {
                w += u;
                n += 1;
                if mid != 0 {
                    w += u;
                }
            }
        }
        if bot != 0 {
            self.stack_into_box(&mut b, f, bot);
        }
        for _ in 0..n {
            self.stack_into_box(&mut b, f, rep);
        }
        if mid != 0 {
            self.stack_into_box(&mut b, f, mid);
            for _ in 0..n {
                self.stack_into_box(&mut b, f, rep);
            }
        }
        if top != 0 {
            self.stack_into_box(&mut b, f, top);
        }
        b.depth = w - b.height;
        b
    }

    /// tex.web 715
    pub fn rebox(&self, mut b: BoxNode, w: i64) -> BoxNode {
        if b.width != w && !b.list.is_empty() {
            if b.vertical {
                b = hpack_natural(vec![Node::Box(b)], self.cur_tag);
            }
            let role = b.role;
            let tag = b.tag.or(self.cur_tag);
            let width = b.width;
            let mut list = std::mem::take(&mut b.list);
            if list.len() == 1 {
                if let Node::Char { font, ch, .. } = &list[0] {
                    let v = font.char_width(&font.char_info(*ch));
                    if v != width {
                        list.push(new_kern(width - v, self.cur_tag));
                    }
                }
            }
            let mut items = Vec::with_capacity(list.len() + 2);
            items.push(Node::Glue(new_glue(SS_GLUE, self.cur_tag)));
            items.extend(list);
            items.push(Node::Glue(new_glue(SS_GLUE, self.cur_tag)));
            let mut r = hpack(items, w, EXACTLY, tag);
            if role.is_some() {
                r.role = role;
            }
            return r;
        }
        b.width = w;
        b
    }

    /// tex.web 716
    pub(crate) fn math_glue(&self, g: &GlueSpec, m: i64) -> GlueSpec {
        let mut n = x_over_n(m, 0o200000);
        let mut f = remainder();
        if f < 0 {
            n -= 1;
            f += 0o200000;
        }
        let mu_mult = |x: i64| nx_plus_y(n, x, xn_over_d(x, f, 0o200000));
        GlueSpec {
            width: mu_mult(g.width),
            stretch_order: g.stretch_order,
            stretch: if g.stretch_order == 0 {
                mu_mult(g.stretch)
            } else {
                g.stretch
            },
            shrink_order: g.shrink_order,
            shrink: if g.shrink_order == 0 {
                mu_mult(g.shrink)
            } else {
                g.shrink
            },
        }
    }

    /// tex.web 717
    pub(crate) fn math_kern(&self, p: &mut KernNode, m: i64) {
        if p.subtype == MU_GLUE {
            let mut n = x_over_n(m, 0o200000);
            let mut f = remainder();
            if f < 0 {
                n -= 1;
                f += 0o200000;
            }
            p.width = nx_plus_y(n, p.width, xn_over_d(p.width, f, 0o200000));
            p.subtype = EXPLICIT;
        }
    }
}
