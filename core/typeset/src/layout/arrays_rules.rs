//! Array helpers: column templates (\@mkpream), lengths and array settings, row gaps, cell pieces, multirow and
//! \hdotsfor. Ported from ui/kernel/src/layout/adapter-arrays.ts.

use super::align::{glue, glue5};
use super::tables::{spec_tokens, tex_scale, ArrayColumn, ArrayPiece, Ctx, BASE_CTX, PT};
use super::{glue_item, style_item, tg, Adapter};
use crate::arith::{decimal_to_scaled, scan_dimen, Units};
use crate::commands::kinds::MathStyle;
use crate::commands::Structure;
use crate::noads::{MItem, DISPLAY_STYLE, SCRIPT_SCRIPT_STYLE, SCRIPT_STYLE, TEXT_STYLE};
use crate::nodes::{
    new_null_box, BoxNode, GlueNode, Leader, Node, RuleNode, FIL, FILL, NORMAL, X_LEADERS,
};
use crate::pack::{hpack, hpack_natural, EXACTLY};
use crate::parse::atoms::array::{array_data, CellWrapper};
use crate::parse::{AtomId, AtomType};
use regex::Regex;
use std::sync::OnceLock;

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("pattern"))
}

impl<'a> Adapter<'a> {
    /// LaTeX's \strutbox at 10pt: .7\baselineskip and .3\baselineskip.
    pub fn strut_dims(&self) -> (i64, i64) {
        (tex_scale(".7", 12 * PT), tex_scale(".3", 12 * PT))
    }

    /// "$\relax <atoms>$" in an alignment cell: an independent text-style formula.
    pub fn cell_formula(&self, mut items: Vec<MItem>, a: AtomId) -> Vec<Node> {
        let tag = tg(a);
        let h = self.typeset(&mut items, TEXT_STYLE, &self.eng.env);
        let on = || Node::Math {
            width: 0,
            subtype: 0,
            tag,
        };
        let mut out = vec![on()];
        out.extend(h);
        out.push(on());
        out
    }

    pub fn hfil(&self, a: AtomId) -> Node {
        glue_item(glue5(0, PT, FIL, 0, 0), NORMAL, tg(a))
    }

    pub fn hskip(&self, w: i64, a: AtomId) -> Node {
        glue_item(glue(w), NORMAL, tg(a))
    }

    /// \arrayrulewidth
    pub fn rule_width(&self) -> i64 {
        self.array_params
            .borrow()
            .rulewidth
            .unwrap_or_else(|| decimal_to_scaled(".4"))
    }

    /// \doublerulesep
    pub fn double_rule_sep(&self) -> i64 {
        self.array_params.borrow().doublerulesep.unwrap_or(2 * PT)
    }

    /// A length as written ("2pt", ".5em") in sp, em and ex of the text font; None if it is none.
    pub fn dimen(&self, text: Option<&str>) -> Option<i64> {
        static RE: OnceLock<Regex> = OnceLock::new();
        let r = re(
            &RE,
            r"^([+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+))\s*(pt|pc|in|bp|cm|mm|dd|cc|sp|em|ex|px)$",
        );
        let c = r.captures(text.unwrap_or("").trim())?;
        let rm = self.text_roman();
        let units = Units {
            em: rm.param(6),
            ex: rm.param(5),
            px: 65781,
        };
        Some(scan_dimen(&c[1], &c[2], &units))
    }

    /// \renewcommand{\arraystretch}{1.5}, \setlength{\arraycolsep}{2pt} ... (an invisible atom): the arrays after
    /// it in its group use the value. False if the atom is none of them.
    pub fn array_setting(&self, latex: &str) -> bool {
        static STRETCH: OnceLock<Regex> = OnceLock::new();
        static LENGTH: OnceLock<Regex> = OnceLock::new();
        let latex = latex.trim();
        let stretch = re(
            &STRETCH,
            r"^\\(?:renewcommand|def|newcommand|providecommand)\s*\{?\s*\\arraystretch\s*\}?\s*\{\s*([0-9]*\.?[0-9]+)\s*\}$",
        );
        if let Some(c) = stretch.captures(latex) {
            self.array_params.borrow_mut().stretch = Some(c[1].to_string());
            return true;
        }
        let length = re(
            &LENGTH,
            r"^\\setlength\s*\{?\s*\\(arraycolsep|tabcolsep|arrayrulewidth|doublerulesep|extrarowheight)\s*\}?\s*\{([^{}]*)\}$",
        );
        let Some(c) = length.captures(latex) else {
            return false;
        };
        let Some(value) = self.dimen(Some(&c[2])) else {
            return false;
        };
        let mut p = self.array_params.borrow_mut();
        match &c[1] {
            "arraycolsep" => p.colsep = Some(value),
            "tabcolsep" => p.tabcolsep = Some(value),
            "arrayrulewidth" => p.rulewidth = Some(value),
            "doublerulesep" => p.doublerulesep = Some(value),
            _ => p.extrarowheight = Some(value),
        }
        true
    }

    /// Row gap of \\[len] in sp; 0 if none.
    pub fn row_gap(&self, a: AtomId, r: usize) -> i64 {
        let Some(g) = array_data(self.tree, a).and_then(|d| d.row_gaps.get(r)) else {
            return 0;
        };
        if g.dimension == 0.0 || g.dimension.is_nan() {
            return 0;
        }
        let v = crate::parse::types::LatexValue::dimension(crate::parse::types::Dimension::new(
            g.dimension,
            Some(g.unit.as_deref().unwrap_or("pt")),
        ));
        self.dimen_of(Some(&v), "pt")
    }

    /// array.sty's \@mkpream (its rules as arydshln makes them): the column templates of a specification.
    pub fn mkpream(&self, spec: &str) -> Vec<ArrayColumn> {
        enum Out {
            Piece(ArrayPiece),
            Amp,
            Column(usize),
        }
        let mut out: Vec<Out> = Vec::new();
        let mut columns: Vec<ArrayColumn> = Vec::new();
        let mut firstamp = true;
        let mut last = 4; // \@lastchclass
        let mut before: Vec<String> = Vec::new();
        let mut last_column: Option<usize> = None;
        let mut content_index = 0;
        macro_rules! addamp {
            () => {
                if firstamp {
                    firstamp = false;
                } else {
                    out.push(Out::Amp);
                }
            };
        }
        macro_rules! classx {
            () => {
                if last == 0 || last == 2 {
                    out.push(Out::Piece(ArrayPiece::Acol));
                    addamp!();
                    out.push(Out::Piece(ArrayPiece::Acol));
                } else if last == 1 {
                    addamp!();
                    out.push(Out::Piece(ArrayPiece::Acol));
                } else if last == 4 {
                    out.push(Out::Piece(ArrayPiece::Acol));
                    firstamp = false;
                } else if last == 5 {
                    addamp!();
                }
            };
        }
        macro_rules! classvi {
            () => {
                if last == 0 || last == 2 {
                    out.push(Out::Piece(ArrayPiece::Acol));
                } else if last == 1 {
                    out.push(Out::Piece(ArrayPiece::Dbl));
                }
            };
        }
        for (ch, arg) in spec_tokens(spec) {
            match ch {
                '|' | ':' | ';' => {
                    classvi!();
                    let pattern = match ch {
                        '|' => "solid".to_string(),
                        ';' => arg.unwrap_or_default(),
                        _ => String::new(),
                    };
                    out.push(Out::Piece(ArrayPiece::Rule(pattern)));
                    last = 1;
                }
                '!' => {
                    classvi!();
                    out.push(Out::Piece(ArrayPiece::Content(
                        arg.unwrap_or_default(),
                        content_index,
                    )));
                    content_index += 1;
                    last = 1;
                }
                '@' => {
                    out.push(Out::Piece(ArrayPiece::Content(
                        arg.unwrap_or_default(),
                        content_index,
                    )));
                    content_index += 1;
                    last = 5;
                }
                '>' => {
                    classx!();
                    before.insert(0, arg.unwrap_or_default()); // \save@decl puts a later declaration first
                    last = 3;
                }
                '<' => {
                    if let Some(c) = last_column {
                        columns[c].after.push(arg.unwrap_or_default());
                    }
                    last = 2;
                }
                _ => {
                    // c, l, r, p{..}, m{..}, b{..}; anything else is `c' (\@preamerr 0)
                    classx!();
                    let align = if "lrpmb".contains(ch) { ch } else { 'c' };
                    columns.push(ArrayColumn {
                        pre: Vec::new(),
                        align,
                        width: arg,
                        before: std::mem::take(&mut before),
                        after: Vec::new(),
                        post: Vec::new(),
                    });
                    last_column = Some(columns.len() - 1);
                    out.push(Out::Column(columns.len() - 1));
                    last = 0;
                }
            }
        }
        if last == 0 || last == 2 {
            out.push(Out::Piece(ArrayPiece::Acol));
        }
        let mut cols: Vec<ArrayColumn> = Vec::new();
        let mut pieces: Vec<ArrayPiece> = Vec::new();
        let mut column: Option<ArrayColumn> = None;
        for x in out {
            match x {
                Out::Amp => {
                    if let Some(mut c) = column.take() {
                        c.post = std::mem::take(&mut pieces);
                        cols.push(c);
                    }
                    pieces.clear();
                }
                Out::Column(i) => {
                    let mut c = columns[i].clone();
                    c.pre = std::mem::take(&mut pieces);
                    column = Some(c);
                }
                Out::Piece(p) => pieces.push(p),
            }
        }
        if let Some(mut c) = column.take() {
            c.post = pieces;
            cols.push(c);
        }
        cols
    }

    /// The pieces of a template (\hskip\col@sep, \vline ...). `gaps`: the atoms of the specification's @{...}
    /// and !{...}, in order.
    pub fn piece(
        &self,
        p: &ArrayPiece,
        a: AtomId,
        ctx: Ctx,
        colsep: i64,
        gaps: &[Vec<AtomId>],
    ) -> Vec<Node> {
        match p {
            ArrayPiece::Acol => vec![self.hskip(colsep, a)],
            // arydshln: \vrule width\arrayrulewidth height0pt depth0pt; the rule is drawn over the rows
            ArrayPiece::Rule(_) => vec![Node::Rule(RuleNode {
                width: self.rule_width(),
                height: 0,
                depth: 0,
                tag: tg(a),
                color: None,
            })],
            ArrayPiece::Dbl => vec![self.hskip(self.double_rule_sep(), a)],
            ArrayPiece::Content(src, index) => {
                // @{...}, !{...}: \d@llarbegin ... \d@llarend
                if let Some(atoms) = gaps.get(*index) {
                    return self.cell_formula(self.list(Some(atoms), ctx), a);
                }
                // LaTeX's own specifications (cases: @{}l@{\quad}l@{})
                let items = if src.trim() == "\\quad" {
                    vec![MItem::Node(self.hskip(self.text_roman().param(6), a))]
                } else {
                    Vec::new()
                };
                self.cell_formula(items, a)
            }
        }
    }

    /// A declaration in a >{...} or <{...}: a math style switch (others have no effect here).
    pub fn decl_style(&self, decl: &str, a: AtomId) -> Vec<MItem> {
        static RE: OnceLock<Regex> = OnceLock::new();
        re(&RE, r"\\[a-zA-Z]+")
            .find_iter(decl)
            .filter_map(|m| match super::kind_of_name(m.as_str()) {
                Some(Structure::MathStyle(style)) => Some(match style {
                    MathStyle::Display => DISPLAY_STYLE,
                    MathStyle::Text => TEXT_STYLE,
                    MathStyle::Script => SCRIPT_STYLE,
                    MathStyle::ScriptScript => SCRIPT_SCRIPT_STYLE,
                }),
                _ => None,
            })
            .map(|s| style_item(s, tg(a)))
            .collect()
    }

    /// The wrappers of a cell (\multicolumn, \multirow, \hdotsfor).
    pub fn cell_wrappers(&self, cell: &[AtomId]) -> Option<&'a Vec<CellWrapper>> {
        cell.first().and_then(|f| self.tree.cell_wrappers.get(f))
    }

    /// A trailing \\ (an empty last row) adds no row in LaTeX (the editor keeps it); followed by rules, it is a row.
    pub fn drops_row(&self, a: AtomId, cells: &[Vec<AtomId>], r: usize, count: usize) -> bool {
        let bottom = array_data(self.tree, a).map_or(0, |d| d.bottom_rules());
        !self.editor
            && bottom == 0
            && r + 1 == count
            && r > 0
            && !cells.iter().any(|c| {
                c.iter().any(|&x| !self.is(x, AtomType::First)) || self.cell_wrappers(c).is_some()
            })
    }

    /// multirow.sty's \multirow[vpos]{n}[bigstruts]{width}[vmove]{text}: the content in a box of no height and
    /// depth, moved to the middle (top, bottom) of the n rows from this one; `ar_h`, `ar_d`: \@arstrutbox.
    pub fn multirow_box(
        &self,
        w: &CellWrapper,
        content: Vec<Node>,
        ar_h: i64,
        ar_d: i64,
        a: AtomId,
    ) -> BoxNode {
        let tag = tg(a);
        let CellWrapper::Multirow {
            rows,
            width,
            vpos,
            bigstruts,
            vmove,
        } = w
        else {
            return new_null_box(tag);
        };
        let (sh, sd) = self.strut_dims();
        let strut = || {
            Node::Rule(RuleNode {
                width: 0,
                height: sh,
                depth: sd,
                tag,
                color: None,
            })
        };
        let width = if width.trim() == "*" || width.trim() == "=" {
            None
        } else {
            self.dimen(Some(width))
        };
        let mut list = vec![strut()];
        list.extend(content);
        list.push(strut());
        let mut line = match width {
            None => hpack_natural(list, tag),
            Some(wd) => {
                list.push(self.hfil(a));
                hpack(list, wd, EXACTLY, tag)
            }
        };
        let vpos = vpos.as_deref().unwrap_or("c").trim();
        let n = rows.trim();
        let negative = n.starts_with('-');
        static RE: OnceLock<Regex> = OnceLock::new();
        let bs =
            re(&RE, r"^(t?)(b?)([0-9]*)$").captures(bigstruts.as_deref().unwrap_or("0").trim());
        let jot = 3 * PT;
        let struts = bs.as_ref().map_or(0, |c| c[3].parse::<i64>().unwrap_or(0));
        let top_jot = bs.as_ref().is_some_and(|c| !c[1].is_empty());
        let bottom_jot = bs.as_ref().is_some_and(|c| !c[2].is_empty());
        let factor = if negative { &n[1..] } else { n };
        let total = tex_scale(factor, ar_h).abs() + tex_scale(factor, ar_d).abs() + struts * jot;
        let (h, d) = (line.height, line.depth);
        let mut dima;
        if !negative {
            if vpos == "t" {
                dima = h;
            } else {
                dima = ar_h + if top_jot { jot } else { 0 };
                if vpos == "b" {
                    dima += ar_d + if bottom_jot { jot } else { 0 };
                }
            }
        } else {
            dima = total;
            if vpos != "b" {
                dima -= ar_d + if bottom_jot { jot } else { 0 };
                if vpos == "t" {
                    dima += -ar_h - if top_jot { jot } else { 0 } + h;
                }
            }
        }
        dima += self.dimen(vmove.as_deref()).unwrap_or(0);
        // \vtop to n rows {\vfill line \vfill}
        let margin = match vpos {
            "t" => 0,
            "b" => total - h,
            _ => crate::arith::js_round((total - h - d) as f64 / 2.0),
        };
        line.shift = -dima + margin + h;
        let mut b = hpack_natural(vec![Node::Box(line)], tag);
        b.height = 0;
        b.depth = 0;
        b
    }

    /// amsmath's \hdotsfor dots: \mkern-s\dotsspace@ \xleaders\hbox{$\mkern s\dotsspace@.\mkern s\dotsspace@$}
    /// \hfill \mkern-s\dotsspace@
    pub fn hdots(&self, spacing: Option<&str>, a: AtomId) -> Vec<MItem> {
        let tag = tg(a);
        let factor = spacing
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("1");
        let s = tex_scale(factor, tex_scale("1.5", PT)); // \dotsspace@ = 1.5mu
        let period = self
            .eng
            .data
            .meanings
            .mathcode
            .get(".")
            .copied()
            .unwrap_or(0);
        let dot = self.math_box(
            vec![
                self.mu_kern(s, tag),
                self.math_char(period, BASE_CTX, tag),
                self.mu_kern(s, tag),
            ],
            TEXT_STYLE,
            tag,
        );
        let leaders = Node::Glue(GlueNode {
            spec: glue5(0, PT, FILL, 0, 0),
            subtype: X_LEADERS,
            leader: Some(Box::new(Leader::Box(dot))),
            tag,
        });
        vec![
            self.mu_kern(-s, tag),
            MItem::Node(leaders),
            self.mu_kern(-s, tag),
        ]
    }
}
