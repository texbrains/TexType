//! Package commands the kernel keeps as plain atoms named by their command: mathtools' brackets, cancel's
//! \cancelto, LaTeX's \fbox, \framebox and \hbox, \nobreak, tensor's indices and mhchem's arrows. Ported from
//! ui/kernel/src/layout/adapter-packages.ts.

use super::align::{glue, glue5, halign, AlignItem, AlignRow, VList, VParams};
use super::tables::{fills, tex_scale, ArrowFill, Ctx, FillPiece, BASE_CTX, PT};
use super::{glue_item, noad_item, style_item, tg, Adapter};
use crate::arith::{decimal_to_scaled, MAX_DIMEN};
use crate::commands::kinds::Space;
use crate::commands::Structure;
use crate::noads::{
    box_field, empty_field, mlist_field, new_noad, MItem, Noad, DISPLAY_STYLE, EMPTY, LEFT_NOAD,
    LIMITS, OP_NOAD, ORD_NOAD, REL_NOAD, SCRIPT_SCRIPT_STYLE, SCRIPT_STYLE, TEXT_STYLE,
    VCENTER_NOAD,
};
use crate::nodes::{
    new_character, new_kern, new_null_box, BoxNode, GlueNode, Leader, Node, RuleNode, Tag,
    A_LEADERS, NORMAL,
};
use crate::pack::{hpack, hpack_natural, vpackage, ADDITIONAL, EXACTLY};
use crate::parse::{Argument, AtomId, AtomType, BranchName};
use std::rc::Rc;

const RUNNING: i64 = -(1 << 30);

/// A label of mhchem's arrows: its material, made afresh at every call.
type Label<'x> = Option<Rc<dyn Fn() -> Vec<MItem> + 'x>>;

impl<'a> Adapter<'a> {
    /// Package commands laid out by their kind. Returns true if handled.
    pub fn package_command(
        &self,
        a: AtomId,
        kind: Structure,
        ctx: Ctx,
        out: &mut Vec<MItem>,
    ) -> bool {
        let tag = tg(a);
        let body = self.body(a);
        match kind {
            // only meaningful in a root's index (surd), where it is read
            Structure::Space(Space::Root { .. }) => true,
            Structure::Space(Space::NoBreak) => {
                out.push(MItem::Node(Node::Penalty {
                    penalty: 10000,
                    tag,
                }));
                true
            }
            Structure::Bracket { under } if body.is_some() => {
                out.push(noad_item(self.bracket(a, ctx, !under)));
                true
            }
            Structure::CancelTo if body.is_some() => {
                out.push(self.palette(a, &|st| self.cancel_to(a, ctx, st)));
                true
            }
            Structure::TextBox {
                options: false,
                frame: true,
            } if body.is_some() => {
                let content = self.text_mode_box(body, ctx, tag);
                out.push(noad_item(
                    self.box_noad(self.frame_box(content, 3 * PT, None, a), tag),
                ));
                true
            }
            Structure::TextBox { options: true, .. } if body.is_some() => {
                out.push(noad_item(self.box_noad(self.frame_box_to(a, ctx), tag)));
                true
            }
            // latex.ltx \mbox#1 = \leavevmode\hbox{#1}: text at the document size in every style
            Structure::TextBox { frame: false, .. } if body.is_some() => {
                out.push(noad_item(
                    self.box_noad(self.text_mode_box(body, ctx, tag), tag),
                ));
                true
            }
            Structure::Indices { star } if body.is_some() => {
                let (sps, sbs) = self.index_lists(body, ctx, star);
                self.attach_index_scripts(out, sps, sbs, tag);
                true
            }
            Structure::ChemArrow => {
                out.push(noad_item(self.chem_arrow(a, ctx)));
                true
            }
            Structure::ChemLap if body.is_some() => {
                out.push(self.chem_llap(a, ctx));
                true
            }
            Structure::ChemSpace => {
                out.push(self.chem_minispace(a));
                true
            }
            Structure::Tensor { star } if body.is_some() => {
                out.push(self.palette(a, &|st| self.tensor(a, ctx, st, star)));
                true
            }
            _ => false,
        }
    }

    /// An argument (args[i]) in sp, or None when absent or not a dimension.
    pub fn arg_dimen(&self, a: AtomId, i: usize) -> Option<i64> {
        match self.at(a).args.as_ref()?.get(i)?.as_ref()? {
            Argument::Value(v)
                if matches!(v.kind, crate::parse::types::ValueKind::Dimension(_)) =>
            {
                Some(self.dimen_of(Some(v), "pt"))
            }
            _ => None,
        }
    }

    fn arg_string(&self, a: AtomId, i: usize) -> Option<String> {
        match self.at(a).args.as_ref()?.get(i)?.as_ref()? {
            Argument::String(s) => Some(s.clone()),
            Argument::Value(v) => v.as_string().map(str::to_string),
            _ => None,
        }
    }

    /// mathtools \overbracket[#1][#2]{#3}, \underbracket: a bracket fill over (under) the content, \limits.
    pub fn bracket(&self, a: AtomId, ctx: Ctx, over: bool) -> Noad {
        let tag = tg(a);
        let fnt = |f: i64| (self.eng.env.fam_fnt)(f, 0);
        let xheight = fnt(2).map_or(0, |f| f.param(5));
        let ld = self.math_code_of("\\braceld", BASE_CTX).unwrap_or(0x37a);
        let ld_height = fnt((ld >> 8) & 15).map_or(0, |f| f.char_height(&f.char_info(ld & 0xff)));
        let t = self.arg_dimen(a, 0).unwrap_or(ld_height);
        let h = self
            .arg_dimen(a, 1)
            .unwrap_or_else(|| tex_scale(".7", xheight));
        let rule = |width: i64, height: i64, depth: i64| RuleNode {
            width,
            height,
            depth,
            tag,
            color: None,
        };
        // \downbracketend: \vrule width #1 depth #2; \upbracketend: \vrule height #2 width #1
        let end = || {
            Node::Rule(if over {
                rule(t, RUNNING, h)
            } else {
                rule(t, h, RUNNING)
            })
        };
        let leaders = Node::Glue(GlueNode {
            spec: glue5(0, PT, 2, 0, 0),
            subtype: A_LEADERS,
            leader: Some(Box::new(Leader::Rule(if over {
                rule(decimal_to_scaled(".4"), t, 0)
            } else {
                rule(decimal_to_scaled(".4"), 0, t)
            }))),
            tag,
        });
        let fill = vec![end(), leaders, end()];
        let content = || {
            let group = noad_item(self.group_noad(self.list(self.body(a), ctx), tag));
            self.cell_formula(
                vec![
                    MItem::Node(self.hfil(a)),
                    style_item(DISPLAY_STYLE, tag),
                    group,
                    MItem::Node(self.hfil(a)),
                ],
                a,
            )
        };
        let kern = self.kern_noalign(tex_scale(".2", xheight), a, true);
        let items = if over {
            vec![
                AlignItem::Row(AlignRow::new(vec![fill])),
                kern,
                AlignItem::Row(AlignRow::new(vec![content()])),
            ]
        } else {
            vec![
                AlignItem::Row(AlignRow::new(vec![content()])),
                kern,
                AlignItem::Row(AlignRow::new(vec![fill])),
            ]
        };
        let mut b = self.ialign_box(items, a, !over);
        b.role = Some(if over { "overbrace" } else { "underbrace" });
        let mut op = new_noad(OP_NOAD, tag);
        op.subtype = LIMITS;
        op.nucleus = box_field(b);
        op
    }

    /// cancel.sty \cancelto{#1}{#2}: the expression with an arrow from its lower left to the value, set past its
    /// upper right, in one style.
    pub fn cancel_to(&self, a: AtomId, ctx: Ctx, style: i64) -> Vec<MItem> {
        let tag = tg(a);
        let value_style = match style {
            DISPLAY_STYLE => TEXT_STYLE,
            TEXT_STYLE => SCRIPT_STYLE,
            _ => SCRIPT_SCRIPT_STYLE,
        };
        let box0 = self.styled_box(style, a, self.list(self.body(a), ctx));
        let mut dimen = box0.width.max(2 * PT);
        let mut totalheight = (box0.height + box0.depth).max(4 * PT);
        let (spec, dimb);
        if totalheight < dimen {
            // wide
            let cnta = (totalheight as f64 * 5.0 / dimen as f64).trunc() as i64;
            dimb = 3 * PT;
            dimen += [5, 5, 4, 3].get(cnta as usize).copied().unwrap_or(2) * PT;
            dimen = dimen.max(9 * PT) + PT;
            spec = ["5441", "5441", "5421", "4443"]
                .get(cnta as usize)
                .copied()
                .unwrap_or("3611");
        } else {
            // tall
            totalheight += 3 * PT;
            let cnta = (dimen as f64 * 5.0 / totalheight as f64).trunc() as usize;
            totalheight += 3 * PT;
            dimen = tex_scale(
                [".25", ".25", ".5", ".75"]
                    .get(cnta)
                    .copied()
                    .unwrap_or("1"),
                totalheight,
            );
            dimb = tex_scale(
                [".8", ".8", "1.2", "1.5"].get(cnta).copied().unwrap_or("2"),
                PT,
            );
            spec = ["0814", "0814", "1812", "2734"]
                .get(cnta)
                .copied()
                .unwrap_or("3611");
        }
        let box0_height = box0.height;
        let mut vc = new_noad(VCENTER_NOAD, tag);
        vc.nucleus = box_field(self.vbox(vec![Node::Box(box0)], tag));
        let tempboxa = self.math_box(vec![noad_item(vc)], TEXT_STYLE, tag);
        let raise = box0_height - tempboxa.height;
        let n: Vec<i64> = spec
            .chars()
            .map(|c| c.to_digit(10).unwrap_or(0) as i64)
            .collect();
        let (n1, n2, n3, n4) = (n[0], n[1], n[2], n[3]);
        // \canto@vector: \setbox\z@\vbox{\boxmaxdepth.5\p@\hbox{\kern-1.2\p@\kern#1\dimen@$#7{#8}\m@th$}}
        let half = PT / 2;
        let above = self.branch(a, BranchName::Above).map(Vec::as_slice);
        let value_box = self.styled_box(value_style, a, self.list(above, ctx));
        let line = hpack_natural(
            vec![
                new_kern(-tex_scale("1.2", PT), tag),
                new_kern(n1 * half, tag),
                Node::Box(value_box),
            ],
            tag,
        );
        let mut zbox =
            vpackage(vec![Node::Box(line)], 0, ADDITIONAL, half, tag).unwrap_or_else(|e| {
                self.fail(e);
                new_null_box(tag)
            });
        zbox.width = 0; // \wd\z@\z@ (\canto@fil = \hidewidth)
        let mut arrow_parts = vec![
            new_kern(dimb, tag),
            Node::Rule(RuleNode {
                width: 0,
                height: RUNNING,
                depth: (dimb as f64 * n4 as f64 / n3 as f64).trunc() as i64,
                tag,
                color: None,
            }),
        ];
        arrow_parts.extend(self.picture_svector(n3, n4, dimen, a));
        let mut arrow_vc = new_noad(VCENTER_NOAD, tag);
        arrow_vc.nucleus =
            box_field(self.vbox(vec![Node::Box(hpack_natural(arrow_parts, tag))], tag));
        // ^{\raise#2\dimen@\copy\z@\kern-\scriptspace}
        let mut raised = zbox.clone();
        raised.shift = -n2 * half;
        arrow_vc.sup = mlist_field(vec![
            noad_item(self.box_noad(raised, tag)),
            MItem::Node(new_kern(-self.eng.env.script_space, tag)),
        ]);
        let hskip = |w: i64, stretch: i64, order: usize| {
            glue_item(glue5(w, stretch, order, 0, 0), NORMAL, tag)
        };
        let hideskip = || hskip(-1000 * PT, 65536, 2);
        let mut first = vec![hideskip()];
        first.extend(self.cell_formula(vec![noad_item(arrow_vc)], a));
        first.push(hideskip());
        let rows = vec![
            AlignItem::Row(AlignRow::new(vec![first])),
            AlignItem::Row(AlignRow::new(vec![vec![
                hskip(0, 65536, 1),
                Node::Box(tempboxa),
                new_kern(zbox.width, tag),
                hskip(0, 65536, 1),
            ]])),
        ];
        // \ooalign
        let ex = self.text_roman().param(5);
        let mut v = VList::new(
            VParams {
                baselineskip: glue(0),
                lineskip: glue(tex_scale(".25", ex)),
                lineskiplimit: -MAX_DIMEN,
            },
            tag,
        );
        halign(rows, &[glue(0)], &mut v, tag);
        let vtop = self.vtop(self.vbox(v.items, tag));
        let mut outer = hpack_natural(vec![Node::Box(vtop)], tag);
        outer.shift = -raise;
        let mut inner = new_noad(ORD_NOAD, tag);
        inner.nucleus = box_field(outer);
        vec![noad_item(self.group_noad(
            vec![MItem::Node(new_kern(0, tag)), noad_item(inner)],
            tag,
        ))]
    }

    /// latex.ltx \vector(x,y){len} for x, y > 0 (\@svector): the \@sline and its arrowhead from line10.
    pub fn picture_svector(&self, xarg: i64, yarg: i64, linelen: i64, a: AtomId) -> Vec<Node> {
        // \vector: |x| must be below 5, else \@badlinearg (nothing drawn); \@svector: |y| below 5
        if xarg.abs() >= 5 || yarg.abs() >= 5 {
            return Vec::new();
        }
        let tag = tg(a);
        let (mut out, clnht, wd, raise) = self.picture_sline_state(xarg, yarg, linelen, a);
        let Ok(f) = self.eng.cache.get("line10", None) else {
            return out;
        };
        // \@getrarrow(#1,#2)
        let y = yarg.abs();
        let mut c = match y {
            0 => 45,
            1 if xarg < 3 => xarg * 24 - 6,
            1 if xarg == 3 => 49,
            1 => 58,
            2 if xarg < 3 => xarg * 24 - 3,
            2 => 51,
            3 => xarg * 16 - 2,
            _ => xarg * 16 + 7,
        };
        if yarg < 0 {
            c += 64;
        }
        out.push(glue_item(glue(-wd), NORMAL, tag));
        let mut head = hpack_natural(vec![new_character(f, c, tag)], tag);
        head.shift = if raise { -clnht } else { clnht };
        out.push(Node::Box(head));
        out
    }

    /// latex.ltx \@iframebox[#1][#2]{#3}: the text in an \hbox to #1 between \fboxsep kerns, framed.
    pub fn frame_box_to(&self, a: AtomId, ctx: Ctx) -> BoxNode {
        let tag = tg(a);
        let content = self.text_mode_box(self.body(a), ctx, tag);
        let Some(width) = self.arg_dimen(a, 0) else {
            return self.frame_box(content, 3 * PT, None, a);
        };
        let pos = self
            .arg_string(a, 1)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let pos = pos.as_deref().unwrap_or("c");
        let (fboxsep, fboxrule) = (3 * PT, decimal_to_scaled(".4"));
        let hss = || glue_item(glue5(0, PT, 1, PT, 1), NORMAL, tag);
        // \bm@c, \bm@l (t), \bm@r (b), \bm@s: \unhbox\@tempboxa with \hss around
        let inner = content.list;
        let mut middle = Vec::new();
        if !matches!(pos, "l" | "t" | "s") {
            middle.push(hss());
        }
        middle.extend(inner);
        if !matches!(pos, "r" | "b" | "s") {
            middle.push(hss());
        }
        let mut list = vec![new_kern(fboxsep, tag)];
        list.extend(middle);
        list.push(new_kern(fboxsep, tag));
        let tempboxa = hpack(list, width, EXACTLY, tag);
        // \@frameb@x{\kern-\fboxrule}
        let tempdima = fboxrule + fboxsep + tempboxa.depth;
        let vglue = |w: i64| glue_item(glue(w), NORMAL, tag);
        let inner_v = self.vbox(
            vec![vglue(fboxsep), Node::Box(tempboxa), vglue(fboxsep)],
            tag,
        );
        let vrule = || {
            Node::Rule(RuleNode {
                width: fboxrule,
                height: RUNNING,
                depth: RUNNING,
                tag,
                color: None,
            })
        };
        let hrule = || {
            Node::Rule(RuleNode {
                width: RUNNING,
                height: fboxrule,
                depth: 0,
                tag,
                color: None,
            })
        };
        let mid = hpack_natural(
            vec![
                vrule(),
                new_kern(-fboxrule, tag),
                Node::Box(inner_v),
                new_kern(-fboxrule, tag),
                vrule(),
            ],
            tag,
        );
        let frame = self.vbox(vec![hrule(), Node::Box(mid), hrule()], tag);
        let mut lowered = hpack_natural(vec![Node::Box(frame)], tag);
        lowered.shift = tempdima;
        let mut outer = hpack_natural(vec![Node::Box(lowered)], tag);
        outer.role = Some("boxed");
        outer
    }

    /// tensor.sty's index lists: each index joins its own list and, unless starred, a phantom of its width joins
    /// the other (\tnsr@Hph); built afresh at every call.
    pub fn index_lists(
        &self,
        items: Option<&[AtomId]>,
        ctx: Ctx,
        star: bool,
    ) -> (Vec<MItem>, Vec<MItem>) {
        let (mut sps, mut sbs) = (Vec::new(), Vec::new());
        for &it in items.unwrap_or(&[]) {
            if self.is(it, AtomType::First) {
                continue;
            }
            let sup = self.branch(it, BranchName::Superscript);
            let sub = self.branch(it, BranchName::Subscript);
            let Some(atoms) = sup.or(sub) else { continue };
            let atoms = Some(atoms.as_slice());
            let item = noad_item(self.group_noad(self.list(atoms, ctx), tg(it)));
            let phantom = (!star).then(|| {
                // \mathpalette\tnsr@Mph{#4}: \makebox[width of $#1{#4}$][c]{$#1\indexmarker$}
                self.palette(it, &|st| {
                    let w = self.styled_box(st, it, self.list(atoms, ctx)).width;
                    let mut b = new_null_box(tg(it));
                    b.width = w;
                    b.role = Some("phantom");
                    vec![noad_item(self.box_noad(b, tg(it)))]
                })
            });
            let (mine, other) = if sup.is_some() {
                (&mut sps, &mut sbs)
            } else {
                (&mut sbs, &mut sps)
            };
            mine.push(item);
            if let Some(p) = phantom {
                other.push(p);
            }
        }
        (sps, sbs)
    }

    /// \tnsr@Fin: ^{sps}_{sbs} on the last noad of `out` (tex.web 1176), both always present.
    pub fn attach_index_scripts(
        &self,
        out: &mut Vec<MItem>,
        sps: Vec<MItem>,
        sbs: Vec<MItem>,
        tag: Tag,
    ) {
        for (sup, list) in [(true, sps), (false, sbs)] {
            let allowed = matches!(out.last(), Some(MItem::Noad(n)) if n.kind >= ORD_NOAD && n.kind < LEFT_NOAD
                && (if sup { n.sup.math_type } else { n.sub.math_type }) == EMPTY);
            if !allowed {
                out.push(noad_item(new_noad(ORD_NOAD, tag)));
            }
            if let Some(MItem::Noad(last)) = out.last_mut() {
                if sup {
                    last.sup = mlist_field(list);
                } else {
                    last.sub = mlist_field(list);
                }
            }
        }
    }

    /// tensor.sty \tensor[pre]{T}{post} in one style: the prescripts' phantom {}^{..}_{..}, then T with the
    /// scripts, the prescripts first, kerned back over T (\tnsr@Krn).
    pub fn tensor(&self, a: AtomId, ctx: Ctx, style: i64, star: bool) -> Vec<MItem> {
        let tag = tg(a);
        let mut out = Vec::new();
        let nucleus = || self.list(self.body(a), ctx);
        let above = self.branch(a, BranchName::Above).map(Vec::as_slice);
        let below = self.branch(a, BranchName::Below).map(Vec::as_slice);
        let (mut sps, mut sbs) = (Vec::new(), Vec::new());
        if self.non_empty(above) {
            // \hphantom{{}\tnsr@Fin}
            let (lsps, lsbs) = self.index_lists(above, ctx, star);
            let mut empty = new_noad(ORD_NOAD, tag);
            empty.nucleus = mlist_field(Vec::new());
            let mut items = vec![noad_item(empty)];
            self.attach_index_scripts(&mut items, lsps, lsbs, tag);
            let mut pb = new_null_box(tag);
            pb.width = self
                .math_box(self.style_list(style, a, items), TEXT_STYLE, tag)
                .width;
            pb.role = Some("phantom");
            out.push(noad_item(self.box_noad(pb, tag)));
            // \tnsr@Krn: \kern-(width of $\tnsr@Obj^{#1}\mkern-1mu$) #1 \kern(width of $\tnsr@Obj$)
            let obj_width = self
                .math_box(self.style_list(style, a, nucleus()), TEXT_STYLE, tag)
                .width;
            let krn = |sup: bool| {
                let pick = |l: (Vec<MItem>, Vec<MItem>)| if sup { l.0 } else { l.1 };
                let mut measure = nucleus();
                self.attach_index_scripts(
                    &mut measure,
                    pick(self.index_lists(above, ctx, star)),
                    Vec::new(),
                    tag,
                );
                // only the superscript is measured (\tnsr@Obj^{#1}): drop the empty subscript again
                if let Some(MItem::Noad(last)) = measure.last_mut() {
                    last.sub = empty_field();
                }
                measure.push(self.mu_kern(-PT, tag));
                let w = self
                    .math_box(self.style_list(style, a, measure), TEXT_STYLE, tag)
                    .width;
                let mut l = vec![MItem::Node(new_kern(-w, tag))];
                l.extend(pick(self.index_lists(above, ctx, star)));
                l.push(MItem::Node(new_kern(obj_width, tag)));
                l
            };
            sps = krn(true);
            sbs = krn(false);
        }
        let (psps, psbs) = self.index_lists(below, ctx, star);
        sps.extend(psps);
        sbs.extend(psbs);
        out.extend(nucleus());
        self.attach_index_scripts(&mut out, sps, sbs, tag);
        out
    }

    /// \llap{\ensuremath{<style>#1}} in each style (mhchem.sty's \__mhchem_output_coreFive_llap:n).
    pub fn chem_llap(&self, a: AtomId, ctx: Ctx) -> MItem {
        let tag = tg(a);
        self.palette(a, &|st| {
            let content = self.math_box(
                self.style_list(st, a, self.list(self.body(a), ctx)),
                TEXT_STYLE,
                tag,
            );
            let hss = glue_item(glue5(0, PT, 1, PT, 1), NORMAL, tag);
            vec![noad_item(self.box_noad(
                hpack(vec![hss, Node::Box(content)], 0, EXACTLY, tag),
                tag,
            ))]
        })
    }

    /// \mhchem@minispace: \kern(0pt - width of ${}^8_8$ + width of $\text{C}^8_8$ - width of $\text{C}^{}_{}$).
    pub fn chem_minispace(&self, a: AtomId) -> MItem {
        let tag = tg(a);
        let eight = || {
            let code = self
                .eng
                .data
                .meanings
                .mathcode
                .get("8")
                .copied()
                .unwrap_or(0);
            mlist_field(vec![self.math_char(code, BASE_CTX, tag)])
        };
        let measure = |base: &dyn Fn() -> Noad, scripts: bool| {
            let mut n = base();
            n.sup = if scripts {
                eight()
            } else {
                mlist_field(Vec::new())
            };
            n.sub = if scripts {
                eight()
            } else {
                mlist_field(Vec::new())
            };
            self.math_box(vec![noad_item(n)], TEXT_STYLE, tag).width
        };
        let empty = || {
            let mut n = new_noad(ORD_NOAD, tag);
            n.nucleus = mlist_field(Vec::new());
            n
        };
        let c = || {
            let id = self.text_id(&self.eng.text.rm, "m", "n", &self.eng.text.sizes[0]);
            self.box_noad(self.text_box("C", &id, tag), tag)
        };
        MItem::Node(new_kern(
            -measure(&empty, true) + measure(&c, true) - measure(&c, false),
            tag,
        ))
    }

    /// \hphantom{#} (\mathpalette\mathph@nt) of a label, followed by \kern<k>.
    fn chem_phantom<'x>(&'x self, a: AtomId, label: Label<'x>, k: i64) -> Label<'x> {
        let label = label?;
        let tag = tg(a);
        Some(Rc::new(move || {
            let mut items = vec![self.palette(a, &|st| {
                let mut b = new_null_box(tag);
                b.width = self
                    .math_box(self.style_list(st, a, label()), TEXT_STYLE, tag)
                    .width;
                b.role = Some("phantom");
                vec![noad_item(self.box_noad(b, tag))]
            })];
            if k != 0 {
                items.push(MItem::Node(new_kern(k, tag)));
            }
            items
        }))
    }

    /// mhchem.sty v4's arrows (\__mhchem_arrow_output:nnn): amsmath's \ext@arrow with an arrow at least 2em long,
    /// and the equilibrium arrows as two of them raised and lowered.
    pub fn chem_arrow(&self, a: AtomId, ctx: Ctx) -> Noad {
        let tag = tg(a);
        let name = self.arg_string(a, 0).unwrap_or_else(|| "yields".into());
        let rm = self.text_roman();
        let (em, ex) = (rm.param(6), rm.param(5));
        let min_length = 2 * em;
        let above_atoms = self.branch(a, BranchName::Above).map(Vec::as_slice);
        let below_atoms = self.branch(a, BranchName::Below).map(Vec::as_slice);
        let above: Label = self
            .non_empty(above_atoms)
            .then(|| Rc::new(move || self.list(above_atoms, ctx)) as Rc<dyn Fn() -> Vec<MItem>>);
        let below: Label = self
            .non_empty(below_atoms)
            .then(|| Rc::new(move || self.list(below_atoms, ctx)) as Rc<dyn Fn() -> Vec<MItem>>);
        const HARPOON_UP: ArrowFill = [
            FillPiece::Bar { double: false },
            FillPiece::Bar { double: false },
            FillPiece::One("\\rightharpoonup"),
        ];
        const HARPOON_DOWN: ArrowFill = [
            FillPiece::One("\\leftharpoondown"),
            FillPiece::Bar { double: false },
            FillPiece::Bar { double: false },
        ];
        let hss = || glue_item(glue5(0, PT, 1, PT, 1), NORMAL, tag);
        let ext = |k1: i64,
                   k2: i64,
                   sup: Label,
                   k4: i64,
                   k5: i64,
                   sub: Label,
                   width: i64,
                   fill: ArrowFill|
         -> MItem {
            let mut list = vec![hss()];
            list.extend(self.arrow_fill(fill, DISPLAY_STYLE, a));
            list.push(hss());
            let mut b = hpack(list, width, EXACTLY, tag);
            b.role = Some("ext-arrow");
            let mut op = new_noad(OP_NOAD, tag);
            op.subtype = LIMITS;
            op.nucleus = box_field(b);
            if let Some(sup) = sup {
                let mut l = vec![self.mu_kern(k1 * PT, tag)];
                l.extend(sup());
                l.push(self.mu_kern(k2 * PT, tag));
                op.sup = mlist_field(l);
            }
            if let Some(sub) = sub {
                let mut l = vec![style_item(SCRIPT_STYLE, tag), self.mu_kern(k4 * PT, tag)];
                l.extend(sub());
                l.push(self.mu_kern(k5 * PT, tag));
                let mut x = self.math_box(l, TEXT_STYLE, tag);
                x.shift = -(tex_scale("1.25", ex) - x.height);
                let mut raised = hpack_natural(vec![Node::Box(x)], tag);
                raised.height = 0;
                op.sub = box_field(hpack_natural(vec![Node::Box(raised)], tag));
            }
            let mut rel = new_noad(REL_NOAD, tag);
            rel.nucleus = mlist_field(vec![noad_item(op)]);
            noad_item(rel)
        };
        // \raisebox{<d>}{$...$} and \rlap{...}
        let shifted = |factor: &str, up: bool, items: Vec<MItem>| {
            let mut b = self.math_box(items, TEXT_STYLE, tag);
            let s = tex_scale(factor, ex);
            b.shift = if up { -s } else { s };
            hpack_natural(vec![Node::Box(b)], tag)
        };
        let raise = |f: &str, items: Vec<MItem>| shifted(f, true, items);
        let lower = |f: &str, items: Vec<MItem>| shifted(f, false, items);
        let rlap = |b: BoxNode| hpack(vec![Node::Box(b), hss()], 0, EXACTLY, tag);
        let pair = |top: BoxNode, bottom: BoxNode| {
            let mut rel = new_noad(REL_NOAD, tag);
            rel.nucleus = mlist_field(vec![
                noad_item(self.box_noad(rlap(top), tag)),
                noad_item(self.box_noad(bottom, tag)),
            ]);
            rel
        };
        let kern = |w: i64| MItem::Node(new_kern(w, tag));
        let one = |m: MItem| match m {
            MItem::Noad(n) => *n,
            _ => new_noad(ORD_NOAD, tag),
        };
        let half_em = tex_scale(".5", em);
        match name.as_str() {
            "yieldsLeft" => one(ext(9, 5, above, 9, 5, below, min_length, fills::LEFT)),
            "mesomerism" => one(ext(9, 9, above, 9, 9, below, min_length, fills::LEFTRIGHT)),
            "yieldsLeftRight" => pair(
                raise(
                    ".44",
                    vec![ext(
                        9,
                        9,
                        above.clone(),
                        9,
                        9,
                        self.chem_phantom(a, below.clone(), 0),
                        min_length,
                        fills::RIGHT,
                    )],
                ),
                lower(
                    ".44",
                    vec![ext(
                        9,
                        9,
                        self.chem_phantom(a, above.clone(), 0),
                        9,
                        9,
                        below,
                        min_length,
                        fills::LEFT,
                    )],
                ),
            ),
            "equilibrium" => pair(
                raise(
                    ".22",
                    vec![if below.is_some() {
                        ext(
                            9,
                            9,
                            above.clone(),
                            9,
                            5,
                            self.chem_phantom(a, below.clone(), 0),
                            min_length,
                            HARPOON_UP,
                        )
                    } else {
                        ext(5, 9, above.clone(), 9, 9, None, min_length, HARPOON_UP)
                    }],
                ),
                lower(
                    ".22",
                    vec![if above.is_some() {
                        ext(
                            5,
                            9,
                            self.chem_phantom(a, above.clone(), 0),
                            9,
                            9,
                            below,
                            min_length,
                            HARPOON_DOWN,
                        )
                    } else {
                        ext(9, 9, None, 9, 5, below, min_length, HARPOON_DOWN)
                    }],
                ),
            ),
            "equilibriumRight" if above.is_none() => pair(
                lower(
                    ".22",
                    vec![
                        kern(half_em),
                        ext(
                            0,
                            0,
                            None,
                            9,
                            5,
                            below.clone(),
                            min_length - em,
                            HARPOON_DOWN,
                        ),
                    ],
                ),
                raise(
                    ".22",
                    vec![if below.is_some() {
                        ext(
                            0,
                            0,
                            None,
                            9,
                            5,
                            self.chem_phantom(a, below.clone(), em),
                            min_length,
                            HARPOON_UP,
                        )
                    } else {
                        ext(0, 0, None, 0, 0, None, min_length, HARPOON_UP)
                    }],
                ),
            ),
            "equilibriumRight" => pair(
                lower(
                    ".22",
                    vec![
                        kern(half_em),
                        ext(
                            5,
                            9,
                            self.chem_phantom(a, above.clone(), -em),
                            9,
                            9,
                            below.clone(),
                            min_length - em,
                            HARPOON_DOWN,
                        ),
                    ],
                ),
                raise(
                    ".22",
                    vec![if below.is_some() {
                        ext(
                            9,
                            9,
                            above.clone(),
                            9,
                            9,
                            self.chem_phantom(a, below.clone(), em),
                            min_length,
                            HARPOON_UP,
                        )
                    } else {
                        ext(5, 9, above.clone(), 0, 0, None, min_length, HARPOON_UP)
                    }],
                ),
            ),
            "equilibriumLeft" if below.is_none() => pair(
                raise(
                    ".22",
                    vec![
                        kern(half_em),
                        ext(5, 9, above.clone(), 0, 0, None, min_length - em, HARPOON_UP),
                    ],
                ),
                lower(
                    ".22",
                    vec![if above.is_some() {
                        ext(
                            5,
                            9,
                            self.chem_phantom(a, above.clone(), em),
                            0,
                            0,
                            None,
                            min_length,
                            HARPOON_DOWN,
                        )
                    } else {
                        ext(0, 0, None, 0, 0, None, min_length, HARPOON_DOWN)
                    }],
                ),
            ),
            "equilibriumLeft" => pair(
                raise(
                    ".22",
                    vec![
                        kern(half_em),
                        ext(
                            9,
                            9,
                            above.clone(),
                            5,
                            9,
                            self.chem_phantom(a, below.clone(), -em),
                            min_length - em,
                            HARPOON_UP,
                        ),
                    ],
                ),
                lower(
                    ".22",
                    vec![if above.is_some() {
                        ext(
                            9,
                            9,
                            self.chem_phantom(a, above.clone(), em),
                            9,
                            9,
                            below.clone(),
                            min_length,
                            HARPOON_DOWN,
                        )
                    } else {
                        ext(0, 0, None, 9, 5, below.clone(), min_length, HARPOON_DOWN)
                    }],
                ),
            ),
            _ => one(ext(5, 9, above, 5, 9, below, min_length, fills::RIGHT)),
        }
    }
}
