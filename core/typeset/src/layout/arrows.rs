//! Over and under: \stackrel, \overset, braces, arrows over and under, extensible arrows, cancel.sty's slashes
//! and LaTeX's picture lines. Ported from ui/kernel/src/layout/adapter-text.ts.

use super::align::{glue, glue5, halign, AlignItem, AlignRow, VList, VParams};
use super::tables::{tex_scale, ArrowFill, Ctx, ExtArrow, FillPiece, LabelSpace, BASE_CTX, PT};
use super::{glue_item, noad_item, style_item, tg, Adapter};
use crate::arith::{decimal_to_scaled, MAX_DIMEN};
use crate::commands::kinds::{ExtArrows, OverPicture, Stack};
use crate::commands::Structure;
use crate::noads::{
    box_field, mlist_field, new_noad, Field, MItem, Noad, DISPLAY_STYLE, LIMITS, OP_NOAD, ORD_NOAD,
    REL_NOAD, SCRIPT_STYLE, TEXT_STYLE, VCENTER_NOAD,
};
use crate::nodes::{
    new_character, new_kern, new_null_box, BoxNode, GlueNode, KernNode, Leader, Node, RuleNode,
    A_LEADERS, C_LEADERS, NORMAL,
};
use crate::pack::{hpack, hpack_natural, EXACTLY};
use crate::parse::atom::AtomKind;
use crate::parse::{AtomId, BranchName};

impl<'a> Adapter<'a> {
    pub fn over_under(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let kind = self.kind_of(a);
        let tag = tg(a);
        let body = self.body(a);
        let above = self.branch(a, BranchName::Above).map(Vec::as_slice);
        let below = self.branch(a, BranchName::Below).map(Vec::as_slice);
        if kind == Some(Structure::Stack(Stack::Class("rel"))) {
            // \stackrel#1#2 = \mathrel{\mathop{#2}\limits^{#1}}
            let mut op = new_noad(OP_NOAD, tag);
            op.subtype = LIMITS;
            op.nucleus = self.field(body, ctx);
            op.sup = self.field(above, ctx);
            let mut rel = new_noad(REL_NOAD, tag);
            rel.nucleus = self.simplify(vec![noad_item(op)]);
            return vec![noad_item(rel)];
        }
        if let Some(Structure::Stack(form @ (Stack::Over | Stack::Under | Stack::Both))) = kind {
            // \binrel@{#2}\binrel@@{\mathop{\kern\z@#2}\limits^{#1}}
            let cls = self.binrel_class(&|| self.list(body, ctx), a);
            let mut op = new_noad(OP_NOAD, tag);
            op.subtype = LIMITS;
            let mut nucleus = vec![MItem::Node(new_kern(0, tag))];
            nucleus.extend(self.list(body, ctx));
            op.nucleus = self.simplify(nucleus);
            if form != Stack::Under && self.non_empty(above) {
                op.sup = self.field(above, ctx);
            }
            if form != Stack::Over && self.non_empty(below) {
                op.sub = self.field(below, ctx);
            }
            if cls == ORD_NOAD {
                return vec![noad_item(self.group_noad(vec![noad_item(op)], tag))];
            }
            let mut w = new_noad(cls, tag);
            w.nucleus = self.simplify(vec![noad_item(op)]);
            return vec![noad_item(w)];
        }
        match kind {
            Some(Structure::OverArrow {
                under,
                picture: OverPicture::Brace,
                ..
            }) => vec![noad_item(self.brace(a, ctx, !under))],
            Some(Structure::OverArrow {
                under,
                picture: OverPicture::Arrow(fill),
                ..
            }) => vec![self.over_arrow(a, ctx, fill, under)],
            Some(Structure::ExtensibleArrow(ExtArrows::One(spec))) => {
                vec![noad_item(self.ext_arrow(a, ctx, spec, None))]
            }
            Some(Structure::ExtensibleArrow(ExtArrows::Pair(upper, lower))) => {
                vec![noad_item(self.ext_harpoons(a, ctx, [upper, lower]))]
            }
            _ => self.fallback(a, ctx),
        }
    }

    /// \cancel, \bcancel, \xcancel (the kernel's enclose notations); others keep their content.
    pub fn enclose(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let AtomKind::Enclose(data) = self.kind(a) else {
            return self.fallback(a, ctx);
        };
        let on = |k: &str| data.notation.iter().any(|(n, v)| n == k && *v);
        let keys: Vec<&str> = data
            .notation
            .iter()
            .filter(|(_, v)| *v)
            .map(|(k, _)| k.as_str())
            .collect();
        let (up, down) = (on("updiagonalstrike"), on("downdiagonalstrike"));
        if keys.is_empty()
            || keys
                .iter()
                .any(|k| *k != "updiagonalstrike" && *k != "downdiagonalstrike")
        {
            return self.fallback(a, ctx);
        }
        // \cancel = \@can@slash{}, \bcancel = \@can@slash{-}, \xcancel = \@can@slash{+}\@can@slash{-}
        let slashes: &[i64] = if up && down {
            &[1, -1]
        } else if down {
            &[-1]
        } else {
            &[1]
        };
        vec![self.palette(a, &|st| self.cancel_box(slashes, st, a, ctx))]
    }

    /// cancel.sty \@cancel#1#2#3: the content in an \hbox, vcentred; the slashes (\line in picture mode) and the
    /// content overlap in an \ooalign, raised back to the content's baseline.
    pub fn cancel_box(&self, slashes: &[i64], style: i64, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let tag = tg(a);
        let box0 = self.styled_box(style, a, self.list(self.body(a), ctx));
        let totalheight = box0.height + box0.depth;
        let mut dimen = box0.height;
        // \setbox\@tempboxa\hbox{$\m@th\vcenter{\box\@tempboxa}$}
        let mut vc = new_noad(VCENTER_NOAD, tag);
        vc.nucleus = box_field(self.vbox(vec![Node::Box(box0)], tag));
        let tempboxa = self.math_box(vec![noad_item(vc)], TEXT_STYLE, tag);
        dimen -= tempboxa.height;
        let hskip = |w: i64, stretch: i64, order: usize| {
            glue_item(glue5(w, stretch, order, 0, 0), NORMAL, tag)
        };
        let hideskip = || hskip(-1000 * PT, 65536, 2); // \hideskip = -1000pt plus 1fill
        let math_on = |subtype: u8| Node::Math {
            width: 0,
            subtype,
            tag,
        };
        let mut rows: Vec<AlignItem> = Vec::new();
        for &sign in slashes {
            let line = hpack_natural(
                self.can_slash_line(sign, tempboxa.width, totalheight, a),
                tag,
            );
            let mut lv = new_noad(VCENTER_NOAD, tag);
            lv.nucleus = box_field(self.vbox(vec![Node::Box(line)], tag));
            let math = self.typeset(&mut vec![noad_item(lv)], TEXT_STYLE, &self.eng.env);
            let mut cell = vec![hideskip(), math_on(0)];
            cell.extend(math);
            cell.push(math_on(1));
            cell.push(hideskip());
            rows.push(AlignItem::Row(AlignRow::new(vec![cell])));
        }
        rows.push(AlignItem::Row(AlignRow::new(vec![vec![
            hskip(0, 65536, 1),
            Node::Box(tempboxa),
            hskip(0, 65536, 1),
        ]])));
        // \ooalign = \lineskiplimit-\maxdimen\oalign: \vtop{\baselineskip\z@skip \lineskip.25ex \ialign{...}}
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
        // {\/\raise\dimen@\hbox{\ooalign{...}}}: in math \/ is a zero kern
        let mut raised = hpack_natural(vec![Node::Box(vtop)], tag);
        raised.shift = -dimen;
        let mut inner = new_noad(ORD_NOAD, tag);
        inner.nucleus = box_field(raised);
        vec![noad_item(self.group_noad(
            vec![MItem::Node(new_kern(0, tag)), noad_item(inner)],
            tag,
        ))]
    }

    /// \vtop: the reference point moves to the baseline of the first box.
    pub fn vtop(&self, mut b: BoxNode) -> BoxNode {
        let h = match b.list.first() {
            Some(Node::Box(f)) => f.height,
            Some(Node::Rule(r)) => r.height,
            _ => 0,
        };
        b.depth = b.depth - h + b.height;
        b.height = h;
        b
    }

    /// cancel.sty \@can@slash: the slope and length of the slash, then \line.
    pub fn can_slash_line(&self, sign: i64, width: i64, totalheight0: i64, a: AtomId) -> Vec<Node> {
        let min_pt = |d: i64, p: i64| if d < p * PT { p * PT } else { d };
        let mut dimen = min_pt(width, 2);
        let mut totalheight = min_pt(totalheight0, 6);
        let (x, y);
        if totalheight < dimen {
            // wide
            dimen = min_pt(dimen, 8);
            let c = (totalheight as f64 * 5.0 / dimen as f64).trunc() as i64;
            dimen += 2 * PT;
            (x, y) = match c {
                0 => (6, 1),
                1 => (4, 1),
                2 => (2, 1),
                3 => (4, 3),
                _ => (1, 1),
            };
        } else {
            // tall
            totalheight = min_pt(totalheight, 8) + 2 * PT;
            let c = (dimen as f64 * 5.0 / totalheight as f64).trunc() as i64;
            let f = match c {
                0 => ".16",
                1 => ".25",
                2 => ".5",
                3 => ".75",
                _ => "1",
            };
            dimen = tex_scale(f, totalheight);
            (x, y) = match c {
                0 => (1, 6),
                1 => (1, 4),
                2 => (1, 2),
                3 => (3, 4),
                _ => (1, 1),
            };
        }
        self.picture_sline(x, sign * y, dimen, a)
    }

    /// latex.ltx \@sline: a slanted \line(x,y){len} of line10 characters (\thinlines).
    pub fn picture_sline(&self, xarg: i64, yarg: i64, linelen: i64, a: AtomId) -> Vec<Node> {
        self.picture_sline_state(xarg, yarg, linelen, a).0
    }

    /// \@sline with the state \@svector goes on with: the nodes, \@clnht, \wd\@linechar, \@upordown.
    pub fn picture_sline_state(
        &self,
        mut xarg: i64,
        yarg: i64,
        linelen: i64,
        a: AtomId,
    ) -> (Vec<Node>, i64, i64, bool) {
        let tag = tg(a);
        let f = match self.eng.cache.get("line10", None) {
            Ok(f) => f,
            Err(e) => {
                self.fail(e);
                return (Vec::new(), 0, 0, yarg > 0);
            }
        };
        let mut out = Vec::new();
        let hskip = |w: i64| glue_item(glue(w), NORMAL, tag);
        let negarg = xarg < 0;
        let yyarg = if negarg { -yarg } else { yarg };
        if negarg {
            xarg = -xarg;
        }
        // \@getlinechar(x,y)
        let c = xarg * 8 - 9 + if yyarg > 0 { yyarg } else { -yyarg + 64 };
        let info = f.char_info(c);
        if !info.exists {
            return (out, 0, 0, yarg > 0);
        }
        let (wd, ht) = (f.char_width(&info), f.char_height(&info));
        if wd == 0 {
            return (out, 0, 0, yarg > 0);
        }
        let raise = yarg > 0; // \@upordown: \raise, else \lower
        let place = |out: &mut Vec<Node>, dist: i64| {
            let mut b = hpack_natural(vec![new_character(f.clone(), c, tag)], tag);
            b.shift = if raise { -dist } else { dist };
            out.push(Node::Box(b));
        };
        let mut clnht = if raise { 0 } else { ht };
        let mut clnwd = wd;
        if negarg {
            out.push(hskip(-wd));
        }
        while clnwd < linelen {
            place(&mut out, clnht);
            if negarg {
                out.push(hskip(-2 * wd));
            }
            clnht += ht;
            clnwd += wd;
        }
        clnht -= ht;
        clnwd -= wd;
        let mut tempdima = linelen - clnwd;
        let tempdimb = tempdima - wd;
        out.push(hskip(if negarg { -tempdimb } else { tempdimb }));
        tempdima *= 1000;
        let tempcnta = (tempdima as f64 / wd as f64).trunc() as i64;
        clnht += ((ht * tempcnta) as f64 / 1000.0).trunc() as i64;
        if linelen < wd {
            out.push(hskip(wd));
        } else {
            place(&mut out, clnht);
        }
        (out, clnht, wd, raise)
    }

    /// \ialign{##...}: rows of horizontal material in internal vertical mode.
    pub fn ialign_box(&self, items: Vec<AlignItem>, a: AtomId, vtop: bool) -> BoxNode {
        let tag = tg(a);
        let mut v = VList::new(
            VParams {
                baselineskip: glue(12 * PT),
                lineskip: glue(PT),
                lineskiplimit: 0,
            },
            tag,
        );
        halign(items, &[glue(0)], &mut v, tag);
        let b = self.vbox(v.items, tag);
        if vtop {
            self.vtop(b)
        } else {
            b
        }
    }

    pub fn kern_noalign(&self, w: i64, a: AtomId, nointerline: bool) -> AlignItem<'static> {
        let tag = tg(a);
        AlignItem::Noalign(Box::new(move |v: &mut VList| {
            v.append(new_kern(w, tag));
            if nointerline {
                v.no_interline_skip();
            }
        }))
    }

    /// fontmath.ltx \downbracefill / \upbracefill as a math formula.
    pub fn brace_fill(&self, down: bool, a: AtomId) -> Vec<Node> {
        if self
            .meaning("\\downbracefill")
            .is_some_and(|m| m.contains("\\br@cext"))
        {
            return self.brace_fill_leaders(down, a);
        }
        let tag = tg(a);
        let ex = |c: i64| self.math_char(0x0300 + c, BASE_CTX, tag); // \braceld etc: \mathord fam3
        let ht = match (self.eng.env.fam_fnt)(3, 0) {
            Some(ex3) => ex3.char_height(&ex3.char_info(0x7a)), // \textfont3: the height of \braceld
            None => 0,
        };
        let leaders = || {
            MItem::Node(Node::Glue(GlueNode {
                spec: glue5(0, PT, 2, 0, 0),
                subtype: A_LEADERS,
                leader: Some(Box::new(Leader::Rule(RuleNode {
                    width: decimal_to_scaled(".4"),
                    height: ht,
                    depth: 0,
                    tag,
                    color: None,
                }))),
                tag,
            }))
        };
        let [l1, r1, l2, r2] = if down {
            [0x7a, 0x7d, 0x7c, 0x7b]
        } else {
            [0x7c, 0x7b, 0x7a, 0x7d]
        };
        self.cell_formula(
            vec![ex(l1), leaders(), ex(r1), ex(l2), leaders(), ex(r2)],
            a,
        )
    }

    /// newtxmath's brace fills: the extension piece \br@cext as \cleaders.
    pub fn brace_fill_leaders(&self, down: bool, a: AtomId) -> Vec<Node> {
        let tag = tg(a);
        let piece = |cmd: &str| {
            self.math_char(self.math_code_of(cmd, BASE_CTX).unwrap_or(0), BASE_CTX, tag)
        };
        let ext = self.math_box(
            vec![
                self.mu_kern(-PT / 2, tag),
                piece("\\br@cext"),
                self.mu_kern(-PT / 2, tag),
            ],
            TEXT_STYLE,
            tag,
        );
        let leaders = || {
            MItem::Node(Node::Glue(GlueNode {
                spec: glue5(0, PT, 2, 0, 0),
                subtype: C_LEADERS,
                leader: Some(Box::new(Leader::Box(ext.clone()))),
                tag,
            }))
        };
        let [l1, r1, l2, r2] = if down {
            ["\\braceld", "\\braceru", "\\bracelu", "\\bracerd"]
        } else {
            ["\\bracelu", "\\bracerd", "\\braceld", "\\braceru"]
        };
        let k = || self.mu_kern(-PT, tag);
        self.cell_formula(
            vec![
                piece(l1),
                k(),
                leaders(),
                k(),
                piece(r1),
                piece(l2),
                k(),
                leaders(),
                k(),
                piece(r2),
            ],
            a,
        )
    }

    /// \overbrace / \underbrace: \mathop{\vbox{\ialign{...}}}\limits
    pub fn brace(&self, a: AtomId, ctx: Ctx, over: bool) -> Noad {
        let tag = tg(a);
        let content = || {
            let mut c = vec![self.hfil(a)];
            let group = noad_item(self.group_noad(self.list(self.body(a), ctx), tag));
            c.extend(self.cell_formula(vec![style_item(DISPLAY_STYLE, tag), group], a));
            c.push(self.hfil(a));
            c
        };
        let items = if over {
            vec![
                self.kern_noalign(3 * PT, a, false),
                AlignItem::Row(AlignRow::new(vec![self.brace_fill(true, a)])),
                self.kern_noalign(3 * PT, a, true),
                AlignItem::Row(AlignRow::new(vec![content()])),
            ]
        } else {
            vec![
                AlignItem::Row(AlignRow::new(vec![content()])),
                self.kern_noalign(3 * PT, a, true),
                AlignItem::Row(AlignRow::new(vec![self.brace_fill(false, a)])),
                self.kern_noalign(3 * PT, a, false),
            ]
        };
        let mut b = self.ialign_box(items, a, !over);
        b.role = Some(if over { "overbrace" } else { "underbrace" });
        let mut op = new_noad(OP_NOAD, tag);
        op.subtype = LIMITS;
        op.nucleus = box_field(b);
        op
    }

    /// amsmath \arrowfill@ in a given style: $\m@th ... #4#1\mkern-7mu\cleaders\hbox{...}\hfill\mkern-7mu#3$
    pub fn arrow_fill(&self, kind: ArrowFill, style: i64, a: AtomId) -> Vec<Node> {
        let tag = tg(a);
        let mut env = self.eng.env_copy();
        env.thick_mu_skip = glue(0);
        env.med_mu_skip = glue(0);
        env.thin_mu_skip = glue(0);
        let minus = || {
            self.math_char(
                self.eng
                    .data
                    .meanings
                    .mathcode
                    .get("-")
                    .copied()
                    .unwrap_or(0),
                BASE_CTX,
                tag,
            )
        };
        let piece = |p: FillPiece| -> Vec<MItem> {
            let name = match p {
                FillPiece::One(name) => name,
                FillPiece::Bar { double: true } => {
                    // amsmath: \Relbar = \mathrel=
                    return vec![self.math_char(0x303d, BASE_CTX, tag)];
                }
                FillPiece::Bar { double: false } => "",
                FillPiece::Group(_) => return Vec::new(),
            };
            if name.is_empty() {
                // amsmath: \relbar = \mathrel{\smash-}
                let smashed = self.palette(a, &|st| {
                    let group = noad_item(self.group_noad(vec![minus()], tag));
                    let mut b = self.math_box(vec![style_item(st, tag), group], TEXT_STYLE, tag);
                    b.height = 0;
                    b.depth = 0;
                    vec![noad_item(self.box_noad(b, tag))]
                });
                let mut rel = new_noad(REL_NOAD, tag);
                rel.nucleus = mlist_field(vec![smashed]);
                return vec![noad_item(rel)];
            }
            if let Some(mc) = self.math_code_of(name, BASE_CTX) {
                return vec![self.math_char(mc, BASE_CTX, tag)];
            }
            // macros (\joinrel, \longrightarrow, ...): LaTeX's math list
            self.template(name, tag).unwrap_or_default()
        };
        let fill_piece = |p: FillPiece| match p {
            FillPiece::Group(pieces) => {
                let list: Vec<MItem> = pieces.iter().flat_map(|&p| piece(p)).collect();
                vec![noad_item(self.group_noad(list, tag))]
            }
            p => piece(p),
        };
        let ts = |mut items: Vec<MItem>| {
            let h = self.typeset(&mut items, TEXT_STYLE, &env);
            let on = || Node::Math {
                width: 0,
                subtype: 0,
                tag,
            };
            let mut out = vec![on()];
            out.extend(h);
            out.push(on());
            out
        };
        let middle = kind[1];
        if let FillPiece::Group(_) = middle {
            return Vec::new();
        }
        let mut fill_items = vec![style_item(style, tag), self.mu_kern(-2 * PT, tag)];
        fill_items.extend(piece(middle));
        fill_items.push(self.mu_kern(-2 * PT, tag));
        let fill_box = hpack_natural(ts(fill_items), tag);
        let cleaders = Node::Glue(GlueNode {
            spec: glue5(0, PT, 2, 0, 0),
            subtype: C_LEADERS,
            leader: Some(Box::new(Leader::Box(fill_box))),
            tag,
        });
        let mut items = vec![style_item(style, tag)];
        items.extend(fill_piece(kind[0]));
        items.push(self.mu_kern(-7 * PT, tag));
        items.push(MItem::Node(cleaders));
        items.push(self.mu_kern(-7 * PT, tag));
        items.extend(fill_piece(kind[2]));
        ts(items)
    }

    /// amsmath \overrightarrow etc.: \mathpalette{\overarrow@\rightarrowfill@}
    pub fn over_arrow(&self, a: AtomId, ctx: Ctx, fill: ArrowFill, under: bool) -> MItem {
        let tag = tg(a);
        self.palette(a, &|st| {
            // $\m@th\hfil#2#3\hfil$ : the \hfil are inside the formula
            let mut list = vec![
                MItem::Node(glue_item(glue5(0, PT, 1, 0, 0), NORMAL, tag)),
                style_item(st, tag),
            ];
            list.extend(self.list(self.body(a), ctx));
            list.push(MItem::Node(glue_item(glue5(0, PT, 1, 0, 0), NORMAL, tag)));
            let content_row = self.cell_formula(list, a);
            let fill_row = self.arrow_fill(fill, st, a);
            let items = if under {
                vec![
                    AlignItem::Row(AlignRow::new(vec![content_row])),
                    self.kern_noalign(tex_scale("1.3", PT), a, true),
                    AlignItem::Row(AlignRow::new(vec![fill_row])),
                ]
            } else {
                vec![
                    AlignItem::Row(AlignRow::new(vec![fill_row])),
                    AlignItem::Noalign(Box::new(|v: &mut VList| v.no_interline_skip())),
                    AlignItem::Row(AlignRow::new(vec![content_row])),
                ]
            };
            let mut b = self.ialign_box(items, a, under);
            b.role = Some("over-arrow");
            vec![noad_item(self.box_noad(b, tag))]
        })
    }

    /// amsmath \ext@arrow (\xrightarrow and friends). `phantom`: the label above (true) or below (false) is a
    /// \phantom of itself (mathtools' harpoon pairs).
    pub fn ext_arrow(&self, a: AtomId, ctx: Ctx, spec: ExtArrow, phantom: Option<bool>) -> Noad {
        let tag = tg(a);
        let [k1, k2, k3, k4] = spec.kerns;
        let below = self.branch(a, BranchName::Below).map(Vec::as_slice);
        let above = self.branch(a, BranchName::Above).map(Vec::as_slice);
        // the label as the macro argument: \phantom{#}, and mathtools' control spaces around it
        let label = |x: Option<&[AtomId]>, is_above: bool| {
            let items = if phantom == Some(is_above) {
                vec![self.phantom_of(&|| self.list(x, ctx), a)]
            } else {
                self.list(x, ctx)
            };
            let mut out = Vec::new();
            if matches!(spec.space, LabelSpace::Pre | LabelSpace::Both) {
                out.extend(self.control_space(a));
            }
            out.extend(items);
            if matches!(spec.space, LabelSpace::Post | LabelSpace::Both) {
                out.extend(self.control_space(a));
            }
            out
        };
        let box0 = hpack_natural(self.arrow_fill(spec.fill, DISPLAY_STYLE, a), tag);
        let label_box = |x: Option<&[AtomId]>, is_above: bool| {
            let list = vec![
                style_item(SCRIPT_STYLE, tag),
                self.mu_kern(k3 * PT, tag),
                noad_item(self.group_noad(label(x, is_above), tag)),
                self.mu_kern(k4 * PT, tag),
            ];
            self.math_box(list, TEXT_STYLE, tag)
        };
        let w = label_box(below, false)
            .width
            .max(label_box(above, true).width)
            .max(box0.width);
        let mut arrow = hpack(box0.list, w, EXACTLY, tag);
        arrow.role = Some("ext-arrow");
        let mut op = new_noad(OP_NOAD, tag);
        op.subtype = LIMITS;
        op.nucleus = box_field(arrow);
        let script = |x: Option<&[AtomId]>, is_above: bool| -> Field {
            let mut items = Vec::new();
            if k1 != 0 {
                items.push(self.mu_kern(k1 * PT, tag));
            }
            items.extend(label(x, is_above));
            if k2 != 0 {
                items.push(self.mu_kern(k2 * PT, tag));
            }
            self.simplify(items)
        };
        // \@ifnotempty: a label with mathtools' control space or a \phantom is never empty
        let spaced = spec.space != LabelSpace::None;
        if self.non_empty(above) || spaced || phantom == Some(true) {
            op.sup = script(above, true);
        }
        if self.non_empty(below) || spaced || phantom == Some(false) {
            op.sub = script(below, false);
        }
        let mut rel = new_noad(REL_NOAD, tag);
        rel.nucleus = mlist_field(vec![noad_item(op)]);
        rel
    }

    /// mathtools \xrightleftharpoons, \xleftrightharpoons: two \ext@arrow boxes, raised and lowered by .22ex.
    pub fn ext_harpoons(&self, a: AtomId, ctx: Ctx, [upper, lower]: [ExtArrow; 2]) -> Noad {
        let tag = tg(a);
        let inner = Ctx {
            display: false,
            ..ctx
        };
        let shift = tex_scale(".22", self.text_roman().param(5));
        let mut top = self.math_box(
            vec![noad_item(self.ext_arrow(a, inner, upper, Some(false)))],
            TEXT_STYLE,
            tag,
        );
        top.shift = -shift;
        let mut box0 = self.math_box(
            vec![noad_item(self.ext_arrow(a, inner, lower, Some(true)))],
            TEXT_STYLE,
            tag,
        );
        box0.shift = shift;
        let back = Node::Kern(KernNode {
            width: -box0.width,
            subtype: NORMAL,
            tag,
            italic: false,
        });
        let mut rel = new_noad(REL_NOAD, tag);
        rel.nucleus = mlist_field(vec![
            noad_item(self.box_noad(top, tag)),
            MItem::Node(back),
            noad_item(self.box_noad(box0, tag)),
        ]);
        rel
    }

    /// latex.ltx \phantom: a \mathpalette box of the material's size, empty.
    pub fn phantom_of(&self, make: &dyn Fn() -> Vec<MItem>, a: AtomId) -> MItem {
        let tag = tg(a);
        self.palette(a, &|st| {
            let b0 = self.styled_box(st, a, make());
            let mut b2 = new_null_box(tag);
            b2.role = Some("phantom");
            b2.height = b0.height;
            b2.depth = b0.depth;
            b2.width = b0.width;
            vec![noad_item(self.box_noad(b2, tag))]
        })
    }
}
