//! Fractions, radicals, accents, delimiters, operators and spacing commands. Ported from
//! ui/kernel/src/layout/adapter-math.ts.

use super::align::{glue, glue5};
use super::tables::{left_fence, right_fence, tex_scale, Ctx, PT};
use super::{glue_item, noad_item, style_item, tg, Adapter};
use crate::arith::{scan_dimen, Units, MAX_DIMEN};
use crate::commands::kinds::{Fraction, Space};
use crate::commands::{Delimiter as Delim, Draw, Font, Structure};
use crate::noads::{
    box_field, char_field, mlist_field, new_noad, ChoiceItem, Delimiter, MItem, Noad, ACCENT_NOAD,
    BIN_NOAD, CLOSE_NOAD, DEFAULT_CODE, DISPLAY_STYLE, FRACTION_NOAD, INNER_NOAD, LEFT_NOAD,
    LIMITS, MIDDLE_NOAD, NO_LIMITS, NULL_DELIMITER, OPEN_NOAD, OP_NOAD, ORD_NOAD, PUNCT_NOAD,
    RADICAL_NOAD, REL_NOAD, RIGHT_NOAD, SCRIPT_SCRIPT_STYLE, SCRIPT_STYLE, TEXT_STYLE,
    VCENTER_NOAD,
};
use crate::nodes::{
    new_kern, new_null_box, new_rule, BoxNode, KernNode, Node, RuleNode, Tag, MU_GLUE, NORMAL,
};
use crate::pack::{hpack_natural, vpackage, EXACTLY};
use crate::parse::atom::AtomKind;
use crate::parse::types::{LatexValue, Limits, ValueKind};
use crate::parse::{Argument, AtomId, AtomType, BranchName};

impl<'a> Adapter<'a> {
    pub fn genfrac(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        // an atom without a command is a \frac
        let kind = match self.cmd(a) {
            "" => Some(Fraction::Command {
                bar: true,
                delims: None,
                style: None,
            }),
            _ => match self.kind_of(a) {
                Some(Structure::Fraction(f)) => Some(f),
                _ => None,
            },
        };
        let tag = tg(a);
        let above = self.branch(a, BranchName::Above).map(Vec::as_slice);
        let below = self.branch(a, BranchName::Below).map(Vec::as_slice);
        let num = self.list_field(above, self.list(above, ctx));
        let den = self.list_field(below, self.list(below, ctx));
        let mut frac = new_noad(FRACTION_NOAD, tag);
        frac.num = Some(num);
        frac.den = Some(den);
        let AtomKind::Genfrac(g) = self.kind(a) else {
            return Vec::new();
        };
        frac.thickness = Some(if g.has_bar_line { DEFAULT_CODE } else { 0 });
        // \above <dimen>, \genfrac's thickness argument
        if let Some(t) = &g.bar_thickness {
            frac.thickness = Some(self.dimen_of(Some(t), "pt"));
        }
        let (ld, rd) = (
            g.left_delim.as_deref().filter(|s| !s.is_empty()),
            g.right_delim.as_deref().filter(|s| !s.is_empty()),
        );
        if ld.is_some() || rd.is_some() {
            frac.left_delim = Some(self.delimiter(ld.unwrap_or(".")));
            frac.right_delim = Some(self.delimiter(rd.unwrap_or(".")));
        }
        // TeX's primitives and amsmath's \frac: {\begingroup#1\endgroup\@@over#2}
        let plain = matches!(
            kind,
            Some(
                Fraction::Command {
                    delims: None,
                    style: None,
                    ..
                } | Fraction::Infix { genfrac: false, .. }
                    | Fraction::InfixDelims { .. }
                    | Fraction::Above { .. }
            )
        );
        if plain {
            return vec![noad_item(self.group_noad(vec![noad_item(frac)], tag))];
        }
        if kind == Some(Fraction::Continued) {
            return self.cfrac(a, ctx);
        }
        // \dfrac, \tfrac, \binom, \dbinom, \tbinom, \genfrac: \@genfrac {#1{\begingroup#4\endgroup#2#3\relax#5}}
        let ms = g.mathstyle_name.as_deref();
        let own = match kind {
            Some(Fraction::Command { style, .. }) => style,
            _ => None,
        };
        let style = if ms == Some("displaystyle") || own == Some("displaystyle") {
            Some(DISPLAY_STYLE)
        } else if ms == Some("textstyle") || own == Some("textstyle") {
            Some(TEXT_STYLE)
        } else if ms == Some("scriptstyle") {
            Some(SCRIPT_STYLE)
        } else if ms == Some("scriptscriptstyle") {
            Some(SCRIPT_SCRIPT_STYLE)
        } else {
            None
        };
        let inner = noad_item(self.group_noad(vec![noad_item(frac)], tag));
        let outer = match style {
            None => vec![inner],
            Some(s) => vec![style_item(s, tag), inner],
        };
        vec![noad_item(self.group_noad(outer, tag))]
    }

    /// amsmath \cfrac: {\displaystyle\frac{\strut#2}{#3}}\kern-\nulldelimiterspace
    pub fn cfrac(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let tag = tg(a);
        let mut strut = new_null_box(tag);
        // \strut: \vrule height .7\baselineskip depth .3\baselineskip (12pt)
        let (sh, sd) = (tex_scale(".7", 12 * PT), tex_scale(".3", 12 * PT));
        strut.list = vec![Node::Rule(RuleNode {
            width: 0,
            height: sh,
            depth: sd,
            tag,
            color: None,
        })];
        strut.height = sh;
        strut.depth = sd;
        let mut strut_noad = new_noad(ORD_NOAD, tag);
        strut_noad.nucleus = box_field(strut);
        let mut num_list = vec![noad_item(strut_noad)];
        // \cfrac[l], [r]: the kernel's align is "left" or "right"
        let align = match self.kind(a) {
            AtomKind::Genfrac(g) => match g.align.as_str() {
                "left" => "l",
                "right" => "r",
                other => other,
            },
            _ => "center",
        };
        let fil = || MItem::Node(glue_item(glue5(0, PT, 2, 0, 0), NORMAL, tag));
        if align == "r" {
            num_list.push(fil());
        }
        let above = self.branch(a, BranchName::Above).map(Vec::as_slice);
        let below = self.branch(a, BranchName::Below).map(Vec::as_slice);
        num_list.extend(self.list(above, ctx));
        if align == "l" {
            num_list.push(fil());
        }
        let mut frac = new_noad(FRACTION_NOAD, tag);
        frac.num = Some(self.list_field(above, num_list));
        frac.den = Some(self.list_field(below, self.list(below, ctx)));
        frac.thickness = Some(DEFAULT_CODE);
        let frac_group = noad_item(self.group_noad(vec![noad_item(frac)], tag));
        let g = self.group_noad(vec![style_item(DISPLAY_STYLE, tag), frac_group], tag);
        vec![
            noad_item(g),
            MItem::Node(Node::Kern(KernNode {
                width: -self.eng.env.null_delimiter_space,
                subtype: NORMAL,
                tag,
                italic: false,
            })),
        ]
    }

    pub fn surd(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let tag = tg(a);
        let index = self.branch(a, BranchName::Above);
        let radical = |body_ctx: Ctx| {
            let mut r = new_noad(RADICAL_NOAD, tag);
            r.left_delim = Some(self.radical_delimiter());
            r.nucleus = self.field(self.body(a), body_ctx);
            r
        };
        // amsmath \leftroot and \uproot in the index set the counts \leftroot@ and \uproot@
        let (mut leftroot, mut uproot) = (0i64, 0i64);
        let mut index_list = Vec::new();
        for &x in index.map(Vec::as_slice).unwrap_or(&[]) {
            let Some(Structure::Space(Space::Root { up })) = self.kind_of(x) else {
                index_list.push(x);
                continue;
            };
            let v = self
                .at(x)
                .args
                .as_ref()
                .and_then(|args| args.first().cloned().flatten());
            let n = match v {
                Some(Argument::Value(LatexValue {
                    kind: ValueKind::Number { number, .. },
                    ..
                })) => number,
                Some(Argument::Value(LatexValue {
                    kind: ValueKind::Dimension(d),
                    ..
                })) => d.dimension,
                _ => 0.0,
            };
            let n = if n.is_finite() { n.trunc() as i64 } else { 0 };
            if up {
                uproot = n;
            } else {
                leftroot = n;
            }
        }
        if self.visible(Some(&index_list)).is_empty() {
            return vec![noad_item(radical(ctx))];
        }
        // amsmath \root#1\of: \setbox\rootbox\hbox{$\m@th\scriptscriptstyle{#1}$} then \mathpalette\r@@t{#2}
        let root_list = vec![
            style_item(SCRIPT_SCRIPT_STYLE, tag),
            noad_item(self.group_noad(self.list(Some(&index_list), ctx), tag)),
        ];
        let rootbox = self.math_box(root_list, TEXT_STYLE, tag);
        let variant = |style: i64| {
            // \setboxz@h{$\m@th#1\sqrtsign{#2}$}
            let box0 = self.math_box(
                vec![style_item(style, tag), noad_item(radical(ctx))],
                TEXT_STYLE,
                tag,
            );
            let mut dimen = box0.height - box0.depth;
            // \setbox\@ne\hbox{$\m@th#1\mskip\uproot@ mu$}; \advance\dimen@ by1.667\wd\@ne
            let box1 = self.math_box(
                vec![style_item(style, tag), self.mu_glue(uproot * PT, tag)],
                TEXT_STYLE,
                tag,
            );
            dimen += tex_scale("1.667", box1.width);
            let mut raised = rootbox.clone();
            raised.shift = -tex_scale(".6", dimen);
            let mut rn = new_noad(ORD_NOAD, tag);
            rn.nucleus = box_field(raised);
            let mut sq = new_noad(ORD_NOAD, tag);
            sq.nucleus = box_field(box0);
            // \mkern-\leftroot@ mu\mkern5mu\raise.6\dimen@\copy\rootbox\mkern-10mu\mkern\leftroot@ mu\box\z@
            vec![
                self.mu_kern(-leftroot * PT, tag),
                self.mu_kern(5 * PT, tag),
                noad_item(rn),
                self.mu_kern(-10 * PT, tag),
                self.mu_kern(leftroot * PT, tag),
                noad_item(sq),
            ]
        };
        let choice = ChoiceItem {
            display: variant(DISPLAY_STYLE),
            text: variant(TEXT_STYLE),
            script: variant(SCRIPT_STYLE),
            script_script: variant(SCRIPT_SCRIPT_STYLE),
            tag,
        };
        vec![noad_item(
            self.group_noad(vec![MItem::Choice(Box::new(choice))], tag),
        )]
    }

    /// \sqrtsign = \radical"270370
    pub fn radical_delimiter(&self) -> Delimiter {
        Delimiter {
            small_fam: 2,
            small_char: 0x70,
            large_fam: 3,
            large_char: 0x70,
        }
    }

    pub fn accent(&self, a: AtomId, ctx: Ctx) -> Noad {
        // an accent atom without a command is drawn as the recorded \hat
        let cmd = match self.cmd(a) {
            "" => "\\hat",
            c => c,
        };
        let tag = tg(a);
        let tpl = self.eng.data.onearg.get(self.recorded_name(cmd));
        let acc = tpl
            .filter(|t| t.mathlist.len() == 1 && t.mathlist[0]["type"] == "accent")
            .map(|t| &t.mathlist[0]);
        let Some(acc) = acc else {
            // amsmath \dddot, \ddddot: LaTeX's list for \cmd{x}, with the argument in place of the x
            if tpl.is_some() {
                let items =
                    self.with_argument(self.template1(cmd, tag), &|| self.list(self.body(a), ctx));
                if let Some(items) = items {
                    return self.group_noad(items, tag);
                }
            }
            // Not a TeX math accent (e.g. an over-arrow or brace): defer to fallback.
            return self.group_noad(self.fallback(a, ctx), tag);
        };
        let mut n = new_noad(ACCENT_NOAD, tag);
        let int = |k: &str| acc[k].as_i64().unwrap_or(0);
        n.accent_chr = Some(char_field(int("fam"), int("code")));
        // amsfonts \widehat, \widetilde: \@mathmeasure\z@\textstyle{#1}, then the AMS accent when \wd\z@ > 2em
        let prefix = "macro:#1->\\@mathmeasure \\z@ \\textstyle {#1}\\ifdim \\wd \\z@ >\\tw@ em\\mathaccent \"";
        let wide = self
            .meaning(cmd)
            .and_then(|m| m.strip_prefix(prefix))
            .and_then(|rest| {
                let hex: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || ('A'..='F').contains(c))
                    .collect();
                let after = &rest[hex.len()..];
                (!hex.is_empty() && after.starts_with("{#1}\\else "))
                    .then(|| i64::from_str_radix(&hex, 16).ok())
                    .flatten()
            });
        if let Some(code) = wide {
            let list = vec![
                style_item(TEXT_STYLE, tag),
                noad_item(self.group_noad(self.list(self.body(a), ctx), tag)),
            ];
            let box0 = self.math_box(list, TEXT_STYLE, tag);
            if box0.width > 2 * self.text_roman().param(6) {
                n.accent_chr = Some(char_field((code >> 8) & 15, code & 255));
            }
        }
        n.nucleus = self.field(self.body(a), ctx);
        n
    }

    /// Delimiter code for "(", "\\langle", "." etc. (\delcode / \delimiter).
    pub fn delimiter(&self, name: &str) -> Delimiter {
        if name.is_empty() || name == "." || name == "\\." {
            return NULL_DELIMITER;
        }
        let meanings = &self.eng.data.meanings;
        let symbol = crate::commands::symbol_named;
        // stmaryrd's \DeclareMathDelimiter (\llbracket, \rrbracket), unless LaTeX's data defines them
        if let Some(Draw::Glyph {
            font: Font::Stmaryrd,
            code,
            large: Some(large),
            ..
        }) = symbol(name).map(|s| s.draw)
        {
            if self.eng.fams.contains_key(&super::tables::fam::STMRY)
                && self.meaning(name).is_none()
            {
                let f = super::tables::fam::STMRY;
                return Delimiter {
                    small_fam: f,
                    small_char: code as i64,
                    large_fam: f,
                    large_char: large as i64,
                };
            }
        }
        // as another name's delimiter: mathtools' \lparen and \rparen (the editor's fences use them too), and \{
        let name = match symbol(name).and_then(|s| s.delimiter) {
            Some(Delim::Like(other)) => other,
            _ => name,
        };
        let code: Option<i64>;
        if name.chars().count() == 1 {
            code = meanings.delcode.get(name).copied().filter(|&d| d > 0);
        } else {
            let key = name;
            let m = self.meaning(key).unwrap_or("");
            let (sy, ex) = (self.eng.role.sy, self.eng.role.ex);
            let family = |large: bool| if large { ex } else { sy };
            // fontmath.ltx delimiters the recorded meanings lack: symbols and largesymbols characters
            let fontmath = match symbol(key).and_then(|s| s.delimiter) {
                Some(Delim::Fontmath { small, large }) => Some(
                    (family(small.0) << 20)
                        | ((small.1 as i64) << 12)
                        | (family(large.0) << 8)
                        | large.1 as i64,
                ),
                _ => None,
            };
            if let Some(dc) = self.delimiter_code_in(m) {
                code = Some(dc & 0xffffff);
            } else if m.is_empty() && fontmath.is_some() {
                code = fontmath;
            } else {
                // a macro for one character (\lbrack -> [) has that character's \delcode
                let one: Option<String> = m
                    .strip_prefix("macro:->")
                    .filter(|r| r.chars().count() == 1)
                    .map(str::to_string)
                    .or_else(|| {
                        (key.chars().count() == 2).then(|| key.chars().nth(1).unwrap().to_string())
                    });
                code = one
                    .and_then(|o| meanings.delcode.get(&o).copied())
                    .filter(|&d| d > 0);
            }
        }
        let Some(code) = code else {
            return NULL_DELIMITER;
        };
        let small = (code >> 12) & 0xfff;
        let large = code & 0xfff;
        Delimiter {
            small_fam: (small >> 8) & 15,
            small_char: small & 255,
            large_fam: (large >> 8) & 15,
            large_char: large & 255,
        }
    }

    fn fences(&self, a: AtomId) -> (&'a str, Option<&'a str>, Option<&'a str>) {
        match self.kind(a) {
            AtomKind::LeftRight {
                variant,
                left_delim,
                right_delim,
            } => (
                variant.as_str(),
                left_delim.as_deref(),
                right_delim.as_deref(),
            ),
            _ => ("", None, None),
        }
    }

    /// The kernel reads `\exp(x)` as a smart fence (a leftright without \left/\right): in LaTeX those are the plain
    /// characters, an open and a close noad at their natural size.
    pub fn left_right_or_fence(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let (variant, l, r) = self.fences(a);
        fn ok(d: Option<&str>) -> Option<&str> {
            d.filter(|d| !d.is_empty() && *d != "?")
        }
        if variant.is_empty() {
            if let (Some(l), Some(r)) = (ok(l), ok(r)) {
                if let (Some(open), Some(close)) =
                    (self.math_code_of(l, ctx), self.math_code_of(r, ctx))
                {
                    let mut out = vec![self.math_char(open, ctx, tg(a))];
                    out.extend(self.list(self.body(a), ctx));
                    out.push(self.math_char(close, ctx, tg(a)));
                    return out;
                }
            }
        }
        vec![noad_item(self.left_right(a, ctx))]
    }

    /// \left...\right. A side the editor still waits for ("?") is the matching delimiter.
    pub fn left_right(&self, a: AtomId, ctx: Ctx) -> Noad {
        let tag = tg(a);
        let (_, l, r) = self.fences(a);
        let mut left = new_noad(LEFT_NOAD, tag);
        left.delim = Some(self.delimiter(if l == Some("?") {
            r.and_then(left_fence).unwrap_or(".")
        } else {
            l.unwrap_or(".")
        }));
        let mut right = new_noad(RIGHT_NOAD, tag);
        right.delim = Some(self.delimiter(if r == Some("?") {
            l.and_then(right_fence).or(l).unwrap_or(".")
        } else {
            r.unwrap_or(".")
        }));
        let mut list = vec![noad_item(left)];
        list.extend(self.list(self.body(a), ctx));
        list.push(noad_item(right));
        let mut inner = new_noad(INNER_NOAD, tag);
        inner.nucleus = mlist_field(list);
        inner
    }

    pub fn middle(&self, a: AtomId) -> Noad {
        let mut m = new_noad(RIGHT_NOAD, tg(a));
        m.subtype = MIDDLE_NOAD;
        let name = self
            .value(a)
            .or(Some(self.cmd(a)).filter(|c| !c.is_empty()))
            .unwrap_or(".");
        m.delim = Some(self.delimiter(name));
        m
    }

    /// amsmath \big etc.: an \hbox of \left<d>\vcenter to <f>\big@size{}\right.
    pub fn sized_delim(&self, a: AtomId) -> Noad {
        let tag = tg(a);
        let (size, delim_type) = match self.kind(a) {
            AtomKind::SizedDelim { delim_type, size } => (*size as i64, delim_type.as_str()),
            _ => (1, ""),
        };
        let f = ["1", "1.5", "2", "2.5"][(size - 1).clamp(0, 3) as usize];
        // \big@size = 1.2\ht\Mathstrutbox@ + 1.2\dp\Mathstrutbox@ (the character of the \mathcode of "(")
        let mc = self
            .eng
            .data
            .meanings
            .mathcode
            .get("(")
            .copied()
            .unwrap_or(0);
        let Some(pf) = (self.eng.env.fam_fnt)((mc >> 8) & 15, 0) else {
            self.fail("TexType layout: no font for \\big".into());
            return new_noad(ORD_NOAD, tag);
        };
        let paren = pf.char_info(mc & 255);
        let big_size =
            tex_scale("1.2", pf.char_height(&paren)) + tex_scale("1.2", pf.char_depth(&paren));
        let mut vc = new_noad(VCENTER_NOAD, tag);
        let vbox = vpackage(Vec::new(), tex_scale(f, big_size), EXACTLY, MAX_DIMEN, tag)
            .unwrap_or_else(|e| {
                self.fail(e);
                new_null_box(tag)
            });
        vc.nucleus = box_field(vbox);
        let mut left = new_noad(LEFT_NOAD, tag);
        left.delim = Some(self.delimiter(self.value(a).unwrap_or(".")));
        let mut right = new_noad(RIGHT_NOAD, tag);
        right.delim = Some(NULL_DELIMITER);
        let mut env = self.eng.env_copy();
        env.null_delimiter_space = 0;
        let b = self.math_box_in(
            vec![noad_item(left), noad_item(vc), noad_item(right)],
            TEXT_STYLE,
            tag,
            &env,
        );
        let cls = match delim_type {
            "mopen" => OPEN_NOAD,
            "mclose" => CLOSE_NOAD,
            "mrel" => REL_NOAD,
            "mbin" => BIN_NOAD,
            "mpunct" => PUNCT_NOAD,
            _ => ORD_NOAD,
        };
        self.box_noad_of(b, tag, cls)
    }

    pub fn operator(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let cmd = self.cmd(a);
        let tag = tg(a);
        let at = self.at(a);
        let templates = &self.eng.data.templates;
        let kind = self.kind_of(a);
        // the name the recorded data and the outline integrals know the command by
        let key = self.recorded_name(cmd);
        let mut items: Option<Vec<MItem>> =
            if let Some(Structure::OperatorName { .. } | Structure::MathOperator) = kind {
                let star = matches!(
                    kind,
                    Some(Structure::OperatorName {
                        limits: crate::commands::kinds::Limits::OverUnder
                    })
                );
                Some(vec![noad_item(self.operator_name(a, ctx, star))])
            } else if let Some(&code) = self.eng.path_ops.get(key) {
                // like amsmath's integrals: \mathop with \nolimits (\ilimits@)
                let mut op = new_noad(OP_NOAD, tag);
                op.nucleus = char_field(super::tables::fam::PATHS, code);
                op.subtype = NO_LIMITS;
                Some(vec![noad_item(op)])
            } else if let (
                Some(Structure::BigOperator {
                    oval: Some(oval), ..
                }),
                false,
            ) = (kind, templates.contains_key(key))
            {
                // drawn as another recorded operator with a contour oval over its signs (as the app's export
                // draws \oiiint: amsmath's \iiint)
                let items = self.template(oval, tag);
                if items.is_some() {
                    self.ovals.borrow_mut().push(a.0);
                }
                items
            } else if at.explicit_subsup_placement
                && at.subsup_placement == Some(Limits::OverUnder)
                && templates.contains_key(&format!("{key}\\limits"))
            {
                // amsmath's multiple integrals: \limits makes the signs one \mathop (\ints@b)
                self.template(&format!("{key}\\limits"), tag)
            } else if let Some(mc) = self.math_code_of(cmd, ctx) {
                Some(vec![self.math_char(mc, ctx, tag)])
            } else {
                self.emboldened(self.template(cmd, tag), ctx)
            };
        if items.as_ref().is_none_or(|i| i.is_empty()) {
            items = Some(self.unknown_symbol(a, ctx, ORD_NOAD));
        }
        let mut items = items.unwrap_or_default();
        // \limits / \nolimits typed explicitly by the user
        if at.explicit_subsup_placement {
            if let Some(MItem::Noad(last)) = items.last_mut() {
                if last.kind == OP_NOAD {
                    last.subtype = match at.subsup_placement {
                        Some(Limits::OverUnder) => LIMITS,
                        Some(Limits::Adjacent) => NO_LIMITS,
                        _ => NORMAL,
                    };
                }
            }
        }
        items
    }

    /// \qopname: \mathop{#1\kern\z@\operator@font#3}\n<limits>limits@
    pub fn operator_name(&self, a: AtomId, ctx: Ctx, star: bool) -> Noad {
        let tag = tg(a);
        let body = self.body(a).unwrap_or(&[]);
        let mut inner: Vec<MItem> = vec![MItem::Node(new_kern(0, tag))];
        let op_ctx = Ctx {
            fam: self.eng.role.rm,
            operator: true,
            ..ctx
        };
        if !body.is_empty() {
            for &b in body {
                if self.is(b, AtomType::First) {
                    continue;
                }
                // TeX's math skips (\, \: \; \!) stay as recorded
                if let Some(Structure::Space(Space::Muskip)) = self.kind_of(b) {
                    inner.extend(self.template(self.cmd(b), tg(b)).unwrap_or_default());
                    continue;
                }
                self.atom(b, op_ctx, &mut inner);
            }
        } else if let Some(v) = self.value(a).filter(|v| !v.is_empty()) {
            for ch in v.chars() {
                inner.extend(self.char_symbol(&ch.to_string(), op_ctx));
            }
        }
        let mut op = new_noad(OP_NOAD, tag);
        op.nucleus = mlist_field(inner);
        op.subtype = if star { NORMAL } else { NO_LIMITS };
        op
    }

    /// `symbol` of a character that is no atom of the formula (an operator name's letters; untagged, as the
    /// original's stand-in atom draws in no atom's colour).
    fn char_symbol(&self, ch: &str, ctx: Ctx) -> Vec<MItem> {
        if let Some(n) =
            crate::commands::outline_of_char(ch).and_then(|s| self.outline_sign(s, false, None))
        {
            return vec![noad_item(n)];
        }
        if let Some(mc) = self.math_code_of(ch, ctx) {
            return vec![self.math_char(mc, ctx, None)];
        }
        if let Some(t) = self.emboldened(self.template(ch, None), ctx) {
            return t;
        }
        self.unknown_text(ch, None, ORD_NOAD)
    }

    pub fn spacing(&self, a: AtomId, _ctx: Ctx) -> Vec<MItem> {
        let cmd = self.cmd(a);
        let tag = tg(a);
        if let Some(tpl) = self.template(cmd, tag) {
            return tpl;
        }
        let width = match self.kind(a) {
            AtomKind::Spacing { width, .. } => width.as_ref(),
            _ => None,
        };
        match self.kind_of(a) {
            Some(Structure::Space(Space::Value { mu: false })) => {
                let w = self.dimen_of(width, "pt");
                vec![MItem::Node(glue_item(glue(w), NORMAL, tag))]
            }
            Some(Structure::Space(Space::Value { mu: true })) => {
                let w = self.dimen_of(width, "mu");
                vec![self.mu_kern(w, tag)]
            }
            _ => Vec::new(),
        }
    }

    /// A LaTeX value as a dimension (dimenFromAtom): em and ex of the current text font; mu lengths come as points.
    pub fn dimen_of(&self, w: Option<&LatexValue>, unit: &str) -> i64 {
        let Some(w) = w else { return 0 };
        let (value, u) = match &w.kind {
            ValueKind::Dimension(d) => (d.dimension, d.unit.as_deref().unwrap_or(unit)),
            _ => (0.0, unit),
        };
        let rm = self.text_roman();
        let units = Units {
            em: rm.param(6),
            ex: rm.param(5),
            px: 65781,
        };
        let text = crate::parse::js::number_to_string(value);
        scan_dimen(&text, if u == "mu" { "pt" } else { u }, &units)
    }

    /// latex.ltx \@rule[#1]#2#3: \hbox{\vrule width #2 height #3+#1 depth -#1}.
    pub fn rule_box(&self, a: AtomId) -> BoxNode {
        let args = self.at(a).args.clone().unwrap_or_default();
        let dimen = |i: usize| match args.get(i).cloned().flatten() {
            Some(Argument::Value(v)) => self.dimen_of(Some(&v), "pt"),
            _ => 0,
        };
        let raise = dimen(0);
        let mut rule = new_rule(tg(a));
        rule.width = dimen(1);
        rule.height = dimen(2) + raise;
        rule.depth = -raise;
        hpack_natural(vec![Node::Rule(rule)], tg(a))
    }

    pub fn mu_kern(&self, width: i64, tag: Tag) -> MItem {
        MItem::Node(Node::Kern(KernNode {
            width,
            subtype: MU_GLUE,
            tag,
            italic: false,
        }))
    }

    pub fn mu_glue(&self, width: i64, tag: Tag) -> MItem {
        MItem::Node(glue_item(glue(width), MU_GLUE, tag))
    }
}
