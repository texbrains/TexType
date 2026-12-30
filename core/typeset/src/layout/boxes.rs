//! Text and boxes: \text runs, text fonts, the command being typed, phantoms, \boxed and \fcolorbox, \llap and
//! friends, \mbox-like text boxes, and amsmath's \binrel@. Ported from ui/kernel/src/layout/adapter-text.ts.

use super::align::glue;
use super::symbols::{NFD_ACCENTED, OT1_ACCENTS, OT1_LETTERS};
use super::tables::{fam, PT};
use super::text::{typeset_text, TextToken};
use super::{glue_item, noad_item, style_item, tg, Adapter};
use crate::arith::{decimal_to_scaled, MAX_DIMEN};
use crate::commands::Structure;
use crate::noads::{
    box_field, mlist_field, new_noad, ChoiceItem, MItem, Noad, BIN_NOAD, DISPLAY_STYLE, ORD_NOAD,
    REL_NOAD, SCRIPT_SCRIPT_STYLE, SCRIPT_STYLE, TEXT_STYLE,
};
use crate::nodes::{new_kern, new_null_box, BoxNode, KernNode, Node, RuleNode, Tag, EXPLICIT};
use crate::pack::{hpack, hpack_natural, vpackage, ADDITIONAL, EXACTLY};
use crate::parse::atom::AtomKind;
use crate::parse::color::{default_background_color_map, default_color_map};
use crate::parse::types::ValueKind;
use crate::parse::{AtomId, AtomType, ParseMode};
use crate::tfm::Font;

impl<'a> Adapter<'a> {
    /// amsmath \text: a \mathchoice of \hbox{text} at 10/10/7/5pt.
    pub fn text_run(&self, run: &[AtomId]) -> Noad {
        let tag = self.run_tag(run);
        let mk = |b: BoxNode| {
            let mut n = new_noad(ORD_NOAD, tag);
            n.nucleus = box_field(b);
            vec![noad_item(n)]
        };
        let choice = ChoiceItem {
            display: mk(self.text_run_box(run, 0)),
            text: mk(self.text_run_box(run, 0)),
            script: mk(self.text_run_box(run, 1)),
            script_script: mk(self.text_run_box(run, 2)),
            tag,
        };
        self.group_noad(vec![MItem::Choice(Box::new(choice))], tag)
    }

    fn native_for(&self, f: &Font) -> Font {
        self.eng.fallback(f.size)
    }

    /// The font of text styled as `style_of` (none: the defaults) at a size (0, 1, 2: the text, script and
    /// scriptscript sizes), and whether it is the editor's letter font.
    fn run_font(&self, style_of: Option<AtomId>, size_index: usize) -> (Font, bool) {
        let s = |k: &str| style_of.and_then(|a| self.style_str(a, k));
        let t = &self.eng.text;
        let ff = s("fontFamily");
        let sans = ff == Some("sans-serif") || ff == Some("cmss");
        let mono = ff == Some("monospace") || ff == Some("cmtt");
        let family = if sans {
            &t.sf
        } else if mono {
            &t.tt
        } else {
            &t.rm
        };
        let series = match s("fontSeries") {
            Some("b" | "bx") => self.eng.text_bold.as_str(),
            _ => "m",
        };
        let shape = match s("fontShape") {
            Some("it") => "it",
            Some("sl") => "sl",
            Some("sc") => "sc",
            _ => "n",
        };
        // roman text in the editor's letter font, when one is chosen
        let letters = if !sans && !mono {
            let slanted = shape == "it" || shape == "sl";
            let f = match (series != "m", slanted) {
                (true, true) => fam::LETTER_BF_IT,
                (true, false) => fam::LETTER_BF,
                (false, true) => fam::LETTER_IT,
                (false, false) => fam::LETTER_UP,
            };
            self.eng
                .fams
                .get(&f)
                .and_then(|row| row[size_index].clone())
        } else {
            None
        };
        match letters {
            Some(f) => (f, true),
            None => (
                self.text_font(&self.text_id(family, series, shape, &t.sizes[size_index])),
                false,
            ),
        }
    }

    /// The nodes of text tokens in a run's font, with \check@icr's italic correction of slanted text (unless a
    /// period or comma follows: `next`).
    fn run_nodes(
        &self,
        parts: Vec<Result<Vec<TextToken>, BoxNode>>,
        f: &Font,
        letters: bool,
        next: Option<&str>,
    ) -> Vec<Node> {
        let fallback = self.native_for(f);
        let mut nodes: Vec<Node> = Vec::new();
        for part in parts {
            match part {
                Ok(tokens) => {
                    let tokens = if letters {
                        tokens
                    } else {
                        self.encode_text(tokens)
                    };
                    nodes.extend(typeset_text(&tokens, f, 1000, Some(&fallback)));
                }
                Err(b) => nodes.push(Node::Box(b)),
            }
        }
        if !letters && f.param(1) > 0 && next != Some(".") && next != Some(",") {
            if let Some(Node::Char { font, ch, tag }) = nodes.last() {
                let italic = font.char_italic(&font.char_info(*ch));
                if italic != 0 {
                    let tag = *tag;
                    nodes.push(Node::Kern(KernNode {
                        width: italic,
                        subtype: EXPLICIT,
                        tag,
                        italic: false,
                    }));
                }
            }
        }
        nodes
    }

    /// \hbox of a text run in its font at a size (0, 1, 2: the text, script and scriptscript sizes).
    pub fn text_run_box(&self, run: &[AtomId], size_index: usize) -> BoxNode {
        // Collapse consecutive spaces as TeX's input reader would (a no-break space is a fixed space, never
        // folded); a tabular in the text is a box between its words.
        let mut parts: Vec<Result<Vec<TextToken>, BoxNode>> = vec![Ok(Vec::new())];
        let mut last_space = false;
        for &a in run {
            if self.is(a, AtomType::Array) {
                parts.push(Err(self.tabular_box(a)));
                parts.push(Ok(Vec::new()));
                last_space = false;
                continue;
            }
            let Some(Ok(tokens)) = parts.last_mut() else {
                continue;
            };
            for ch in self.value(a).unwrap_or("").chars() {
                if ch == '\u{a0}' {
                    tokens.push(TextToken::FixedSpace { tag: tg(a) });
                    last_space = false;
                } else if ch == ' ' {
                    if !last_space {
                        tokens.push(TextToken::Space { tag: tg(a) });
                    }
                    last_space = true;
                } else {
                    tokens.push(TextToken::Char {
                        code: ch as i64,
                        tag: tg(a),
                    });
                    last_space = false;
                }
            }
        }
        let (f, letters) = self.run_font(Some(run[0]), size_index);
        let next = self
            .right_sibling(run[run.len() - 1])
            .and_then(|n| self.value(n));
        let nodes = self.run_nodes(parts, &f, letters, next);
        hpack_natural(nodes, self.run_tag(run))
    }

    /// Characters as a text run styled as `style_of` (amsmath's tag parentheses), tagged `tag`.
    pub fn text_chars_box(
        &self,
        chars: &[char],
        style_of: Option<AtomId>,
        size_index: usize,
        tag: Tag,
    ) -> BoxNode {
        let tokens = chars
            .iter()
            .map(|&ch| {
                if ch == ' ' {
                    TextToken::Space { tag }
                } else {
                    TextToken::Char {
                        code: ch as i64,
                        tag,
                    }
                }
            })
            .collect();
        let (f, letters) = self.run_font(style_of, size_index);
        hpack_natural(self.run_nodes(vec![Ok(tokens)], &f, letters, None), tag)
    }

    /// The command being typed (\alph...): its raw characters in typewriter type, at the size of the style it is
    /// typed in.
    pub fn latex_input(&self, a: AtomId) -> MItem {
        let atoms: Vec<AtomId> = if self.is(a, AtomType::LatexGroup) {
            self.body(a).unwrap_or(&[]).to_vec()
        } else {
            vec![a]
        };
        let mut tokens = Vec::new();
        for &c in &atoms {
            if self.is(c, AtomType::First) {
                continue;
            }
            for ch in self.value(c).unwrap_or("").chars() {
                tokens.push(if ch == ' ' {
                    TextToken::Space { tag: tg(c) }
                } else {
                    TextToken::Char {
                        code: ch as i64,
                        tag: tg(c),
                    }
                });
            }
        }
        let at_size = |size: usize| {
            let f = self.text_font(&self.text_id(
                &self.eng.text.tt,
                "m",
                "n",
                &self.eng.text.sizes[size],
            ));
            let fallback = self.native_for(&f);
            let mut b = hpack_natural(typeset_text(&tokens, &f, 1000, Some(&fallback)), tg(a));
            if let Some(&first) = atoms.first().filter(|&&x| self.is(x, AtomType::First)) {
                b.first_tag = tg(first);
            }
            vec![noad_item(self.box_noad(b, tg(a)))]
        };
        self.palette(a, &|style| {
            at_size(if style >= SCRIPT_SCRIPT_STYLE {
                2
            } else if style >= SCRIPT_STYLE {
                1
            } else {
                0
            })
        })
    }

    /// Accented and special Latin letters in the OT1 encoding, as ot1enc.def sets them: é is \'e (\accent19 e, on
    /// a dotless i for í), ß is \ss. Letters the encoding has neither way keep the fallback font.
    pub fn encode_text(&self, tokens: Vec<TextToken>) -> Vec<TextToken> {
        if self.eng.text.encoding != "OT1" {
            return tokens;
        }
        tokens
            .into_iter()
            .map(|t| {
                let TextToken::Char { code, tag } = t else {
                    return t;
                };
                if code < 0x80 {
                    return t;
                }
                let Some(ch) = char::from_u32(code as u32) else {
                    return t;
                };
                if let Some(&(_, letter)) = OT1_LETTERS.iter().find(|(c, _)| *c == ch) {
                    return TextToken::Char { code: letter, tag };
                }
                let Some(&(_, base, mark)) = NFD_ACCENTED.iter().find(|(c, _, _)| *c == ch) else {
                    return t;
                };
                let Some(&(_, accent)) = OT1_ACCENTS.iter().find(|(m, _)| *m == mark) else {
                    return t;
                };
                let base_code = match base {
                    'i' => 0x10,
                    'j' => 0x11,
                    b => b as i64,
                };
                TextToken::Accent {
                    accent,
                    code: base_code,
                    composed: code,
                    below: accent == 0x18,
                    tag,
                }
            })
            .collect()
    }

    /// An NFSS font identifier of the profile's encoding ("OT1/cmr/m/n/10").
    pub fn text_id(&self, family: &str, series: &str, shape: &str, size: &str) -> String {
        format!(
            "{}/{family}/{series}/{shape}/{size}",
            self.eng.text.encoding
        )
    }

    pub fn text_font(&self, nfss_id: &str) -> Font {
        let fonts = &self.eng.data.text_fonts;
        let name = fonts.get(nfss_id).or_else(|| {
            let t = &self.eng.text;
            fonts.get(&self.text_id(&t.rm, "m", "n", &t.sizes[0]))
        });
        let font = name.map(|n| self.eng.cache.by_fontname(n));
        match font {
            Some(Ok(Some(f))) => f,
            other => {
                if let Some(Err(e)) = other {
                    self.fail(e);
                } else {
                    self.fail(format!("TexType layout: no text font {nfss_id}"));
                }
                // any font, so the layout goes on (the formula is rejected)
                (self.eng.env.fam_fnt)(0, 0).expect("family 0")
            }
        }
    }

    /// The document's text font at 10pt (\rmfamily, upright, medium): em, ex and inter-word glue.
    pub fn text_roman(&self) -> Font {
        let t = &self.eng.text;
        self.text_font(&self.text_id(&t.rm, "m", "n", &t.sizes[0]))
    }

    /// What the editor's caret is measured from (geometry::caret_metrics): the roman "d", amsmath's \Mathstrut@
    /// parenthesis and the math italic "x".
    pub fn caret_fonts(&self) -> crate::geometry::CaretFonts {
        let rm = self.text_roman();
        let of = |ch: &str| {
            let mc = self
                .eng
                .data
                .meanings
                .mathcode
                .get(ch)
                .copied()
                .unwrap_or(0);
            let f =
                (self.eng.env.fam_fnt)((mc >> 8) & 15, 0).expect("the profile has the math fonts");
            let i = f.char_info(mc & 255);
            (f, i)
        };
        let (pf, pi) = of("(");
        let (xf, xi) = of("x");
        crate::geometry::CaretFonts {
            d_height: rm.char_height(&rm.char_info(0x64)) as f64,
            paren_height: pf.char_height(&pi) as f64,
            paren_depth: pf.char_depth(&pi) as f64,
            x_width: xf.char_width(&xi) as f64,
        }
    }

    /// An \hbox of plain text in one font (unknown symbols, errors).
    pub fn text_box(&self, text: &str, nfss_id: &str, tag: Tag) -> BoxNode {
        let tokens: Vec<TextToken> = text
            .chars()
            .map(|ch| {
                if ch == ' ' {
                    TextToken::Space { tag }
                } else {
                    TextToken::Char {
                        code: ch as i64,
                        tag,
                    }
                }
            })
            .collect();
        let f = self.text_font(nfss_id);
        let fallback = self.native_for(&f);
        hpack_natural(typeset_text(&tokens, &f, 1000, Some(&fallback)), tag)
    }

    /// \mathpalette: one variant per style, as a \mathchoice.
    pub fn palette(&self, a: AtomId, make: &dyn Fn(i64) -> Vec<MItem>) -> MItem {
        // every variant is typeset ahead, but only the one for the style TeX meets is kept: the atom scales the
        // editor records come from that one alone
        let scales = self.eng.env.atom_scales.borrow_mut().take();
        let choice = MItem::Choice(Box::new(ChoiceItem {
            display: make(DISPLAY_STYLE),
            text: make(TEXT_STYLE),
            script: make(SCRIPT_STYLE),
            script_script: make(SCRIPT_SCRIPT_STYLE),
            tag: tg(a),
        }));
        *self.eng.env.atom_scales.borrow_mut() = scales;
        choice
    }

    /// The material in a style, grouped, as a box (\setbox\z@\hbox{$\m@th#1{#2}$}).
    pub fn styled_box(&self, style: i64, a: AtomId, items: Vec<MItem>) -> BoxNode {
        let group = noad_item(self.group_noad(items, tg(a)));
        self.math_box(self.style_list(style, a, vec![group]), TEXT_STYLE, tg(a))
    }

    /// \phantom, \vphantom, \hphantom (latex.ltx \mathph@nt + \finph@nt), \smash.
    pub fn phantom(&self, a: AtomId, ctx: super::tables::Ctx) -> Vec<MItem> {
        let kind = self.kind_of(a);
        let body = self.body(a);
        let tag = tg(a);
        if kind == Some(Structure::Smash) {
            // amsmath \smash[tb]: \setbox\z@\hbox{$\m@th#1{#2}$} then zero ht and/or dp
            let (sh, sd) = match self.kind(a) {
                AtomKind::Phantom {
                    smash_height,
                    smash_depth,
                    ..
                } => (*smash_height, *smash_depth),
                _ => (true, true),
            };
            let which = if !sh {
                "b"
            } else if !sd {
                "t"
            } else {
                "tb"
            };
            return vec![self.palette(a, &|st| {
                let mut b = self.styled_box(st, a, self.list(body, ctx));
                if which != "b" {
                    b.height = 0;
                }
                if which != "t" {
                    b.depth = 0;
                }
                vec![noad_item(self.box_noad(b, tag))]
            })];
        }
        // what a phantom keeps of its body (\phantom, and an atom without a command: all of it)
        let (v, h) = match kind {
            Some(Structure::Phantom { width, height, .. }) => (!height, !width),
            _ => (true, true),
        };
        vec![self.palette(a, &|st| {
            let b0 = self.styled_box(st, a, self.list(body, ctx));
            let mut b2 = new_null_box(tag);
            b2.role = Some("phantom");
            if v {
                b2.height = b0.height;
                b2.depth = b0.depth;
            }
            if h {
                b2.width = b0.width;
            }
            vec![noad_item(self.box_noad(b2, tag))]
        })]
    }

    /// \boxed{#1} = \fbox{\m@th$\displaystyle#1$}; xcolor \fcolorbox{f}{b}{#1} =
    /// \color@b@x{\fboxsep\z@\color{f}\fbox}{\color{b}}{#1}.
    pub fn box_atom(&self, a: AtomId, ctx: super::tables::Ctx) -> Vec<MItem> {
        // an atom without a command is a \boxed
        let kind = match self.cmd(a) {
            "" => Some(Structure::Boxed),
            _ => self.kind_of(a),
        };
        let tag = tg(a);
        if let Some(
            Structure::Boxed
            | Structure::TextBox {
                frame: true,
                options: false,
            },
        ) = kind
        {
            let list = self.style_list(DISPLAY_STYLE, a, self.list(self.body(a), ctx));
            let content = self.math_box(list, TEXT_STYLE, tag);
            return vec![noad_item(
                self.box_noad(self.frame_box(content, 3 * PT, None, a), tag),
            )];
        }
        if kind == Some(Structure::FrameColorBox) {
            let AtomKind::Box(data) = self.kind(a) else {
                return self.fallback(a, ctx);
            };
            // the kernel resolves xcolor names and mixes (frameColorValue, backgroundColorValue)
            let string = |v: &Option<crate::parse::types::LatexValue>| {
                v.as_ref().and_then(|v| match &v.kind {
                    ValueKind::String(s) => Some(s.clone()),
                    _ => None,
                })
            };
            let bg = string(&data.backgroundcolor)
                .map(|s| default_background_color_map(&s).unwrap_or(s))
                .unwrap_or_else(|| "yellow".into());
            let content = self.text_mode_box(self.body(a), ctx, tag);
            let mut parts = self.color_box(content, &bg, tag);
            let MItem::Noad(noad) = parts.pop().expect("box") else {
                return Vec::new();
            };
            let MItem::Node(back) = parts.pop().expect("glue") else {
                return Vec::new();
            };
            let MItem::Node(block) = parts.pop().expect("rule") else {
                return Vec::new();
            };
            let boxed = noad
                .nucleus
                .boxed
                .map(|b| *b)
                .unwrap_or_else(|| new_null_box(tag));
            let inner = hpack_natural(vec![block, back, Node::Box(boxed)], tag);
            let frame = string(&data.framecolor).map(|s| default_color_map(&s).unwrap_or(s));
            return vec![noad_item(
                self.box_noad(self.frame_box(inner, 0, frame, a), tag),
            )];
        }
        self.fallback(a, ctx)
    }

    /// latex.ltx \llap, \rlap, \clap: \hb@xt@\z@{\hss#1}, {#1\hss}, {\hss#1\hss}; mathtools \mathllap etc.:
    /// {}\llap{$\m@th<style>{#1}$} in the current style. Text in the argument is LaTeX's box of text.
    pub fn overlap(&self, a: AtomId, ctx: super::tables::Ctx) -> Vec<MItem> {
        let Some(Structure::Lap { align, math, .. }) = self.kind_of(a) else {
            return self.fallback(a, ctx);
        };
        let side = match align {
            "left" => 'l',
            "right" => 'r',
            _ => 'c',
        };
        let tag = tg(a);
        let hss = || {
            glue_item(
                super::align::glue5(0, PT, 1, PT, 1),
                crate::nodes::NORMAL,
                tag,
            )
        };
        let lap = |content: BoxNode| {
            let mut list = Vec::new();
            if side != 'r' {
                list.push(hss());
            }
            list.push(Node::Box(content));
            if side != 'l' {
                list.push(hss());
            }
            hpack(list, 0, EXACTLY, tag)
        };
        let body = self.body(a);
        let in_style = || {
            self.palette(a, &|st| {
                let b = self.styled_box(st, a, self.list(body, ctx));
                vec![noad_item(self.box_noad(lap(b), tag))]
            })
        };
        if !math {
            let text = body
                .unwrap_or(&[])
                .iter()
                .any(|&x| self.mode(x) == ParseMode::Text);
            return vec![if text {
                noad_item(self.box_noad(lap(self.text_mode_box(body, ctx, tag)), tag))
            } else {
                in_style()
            }];
        }
        let mut empty = new_noad(ORD_NOAD, tag);
        empty.nucleus = mlist_field(Vec::new());
        vec![noad_item(empty), in_style()]
    }

    /// latex.ltx \@frameb@x: the box framed by \fboxrule rules \fboxsep away.
    pub fn frame_box(
        &self,
        content: BoxNode,
        fboxsep: i64,
        color: Option<String>,
        a: AtomId,
    ) -> BoxNode {
        let tag = tg(a);
        let fboxrule = decimal_to_scaled(".4");
        let tempboxa = hpack_natural(
            vec![
                new_kern(fboxsep, tag),
                Node::Box(content),
                new_kern(fboxsep, tag),
            ],
            tag,
        );
        let tempdima = fboxrule + fboxsep + tempboxa.depth;
        let vglue = |w: i64| glue_item(glue(w), crate::nodes::NORMAL, tag);
        let inner_v = self.vbox(
            vec![vglue(fboxsep), Node::Box(tempboxa), vglue(fboxsep)],
            tag,
        );
        let running = -(1i64 << 30);
        let vrule = || {
            Node::Rule(RuleNode {
                width: fboxrule,
                height: running,
                depth: running,
                tag,
                color: color.clone(),
            })
        };
        let hrule = || {
            Node::Rule(RuleNode {
                width: running,
                height: fboxrule,
                depth: 0,
                tag,
                color: color.clone(),
            })
        };
        let middle = hpack_natural(vec![vrule(), Node::Box(inner_v), vrule()], tag);
        let frame = self.vbox(vec![hrule(), Node::Box(middle), hrule()], tag);
        let mut lowered = hpack_natural(vec![Node::Box(frame)], tag);
        lowered.shift = tempdima;
        let mut outer = hpack_natural(vec![Node::Box(lowered)], tag);
        outer.role = Some("boxed");
        outer
    }

    /// vpack(list, natural); an error is recorded.
    pub fn vbox(&self, list: Vec<Node>, tag: Tag) -> BoxNode {
        vpackage(list, 0, ADDITIONAL, MAX_DIMEN, tag).unwrap_or_else(|e| {
            self.fail(e);
            new_null_box(tag)
        })
    }

    /// An \hbox of text-mode material: text runs at 10pt, $...$ in text style.
    pub fn text_mode_box(
        &self,
        atoms: Option<&[AtomId]>,
        ctx: super::tables::Ctx,
        tag: Tag,
    ) -> BoxNode {
        let mut parts: Vec<Node> = Vec::new();
        let visible = self.visible(atoms);
        for styled in self.style_runs(&visible, Some(ctx), true) {
            // a style run may hold text and $...$ math (\tag{if $x$})
            let mut runs: Vec<Vec<AtomId>> = Vec::new();
            for x in styled {
                let text = self.mode(x) == ParseMode::Text;
                match runs.last_mut() {
                    Some(last) if (self.mode(last[0]) == ParseMode::Text) == text => last.push(x),
                    _ => runs.push(vec![x]),
                }
            }
            for run in runs {
                if self.mode(run[0]) == ParseMode::Text {
                    parts.push(Node::Box(self.text_run_box(&run, 0)));
                } else {
                    let mut items = Vec::new();
                    self.coloured_runs(&run, ctx, &mut items);
                    parts.push(Node::Box(self.math_box(items, TEXT_STYLE, tg(run[0]))));
                }
            }
        }
        hpack_natural(parts, tag)
    }

    /// amsbsy \pmb in math (\mathpalette\pmb@): box 8 = {#2} in the style; \binrel@{#2}\binrel@@{\mkern-.8mu
    /// \copy8 \kern-\wd8\mkern.4mu\raise\pmbraise@\copy8 \kern-\wd8\mkern.4mu\box8}, \pmbraise@ the width of
    /// \mkern.5mu in the style. `arg` is the macro argument atom.
    pub fn pmb(&self, arg: AtomId, ctx: super::tables::Ctx) -> Vec<MItem> {
        let tag = tg(arg);
        let body = self.body(arg);
        let class = self.binrel_class(&|| self.list(body, ctx), arg);
        let choice = self.palette(arg, &|st| {
            let box8 = self.styled_box(st, arg, self.list(body, ctx));
            let half_mu = vec![style_item(st, tag), self.mu_kern(PT / 2, tag)];
            let mut raised = box8.clone();
            raised.shift = -self.math_box(half_mu, TEXT_STYLE, tag).width;
            let back = || MItem::Node(new_kern(-box8.width, tag));
            let mu = |s: &str| self.mu_kern(decimal_to_scaled(s), tag);
            let list = vec![
                self.mu_kern(-decimal_to_scaled(".8"), tag),
                noad_item(self.box_noad(box8.clone(), tag)),
                back(),
                mu(".4"),
                noad_item(self.box_noad(raised, tag)),
                back(),
                mu(".4"),
                noad_item(self.box_noad(box8.clone(), tag)),
            ];
            let mut n = new_noad(class, tag);
            n.nucleus = mlist_field(list);
            vec![noad_item(n)]
        });
        vec![choice]
    }

    /// amsmath \binrel@: the class (bin/rel/ord) of a math list, by measurement.
    pub fn binrel_class(&self, make: &dyn Fn() -> Vec<MItem>, a: AtomId) -> u8 {
        let tag = tg(a);
        let mut env = self.eng.env_copy();
        env.thin_mu_skip = glue(0);
        env.med_mu_skip = glue(-PT);
        env.thick_mu_skip = glue(PT);
        let box2 = self.math_box_in(make(), TEXT_STYLE, tag, &env);
        let empty = || {
            let mut n = new_noad(ORD_NOAD, tag);
            n.nucleus = mlist_field(Vec::new());
            noad_item(n)
        };
        let mut list = vec![empty()];
        list.extend(make());
        list.push(empty());
        let box0 = self.math_box_in(list, TEXT_STYLE, tag, &env);
        let w = box0.width - box2.width;
        if w < 0 {
            BIN_NOAD
        } else if w > 0 {
            REL_NOAD
        } else {
            ORD_NOAD
        }
    }
}
