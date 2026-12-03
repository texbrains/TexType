//! amsmath's display environments (align, flalign, alignat, gather, multline, equation), LaTeX's eqnarray, tags,
//! \intertext and mathtools' cases. Ported from ui/kernel/src/layout/adapter-displays.ts.

use super::align::{glue, glue5, halign, AlignItem, AlignRow, VList, VParams};
use super::tables::{is_intertext_atom, is_tag_atom, tex_scale, trim_text, Ctx, PT};
use super::{glue_item, noad_item, style_item, tg, Adapter};
use crate::arith::div;
use crate::commands::{Rows, Structure};
use crate::noads::{
    box_field, mlist_field, new_noad, MItem, Noad, DISPLAY_STYLE, ORD_NOAD, VCENTER_NOAD,
};
use crate::nodes::{new_kern, BoxNode, Node, NORMAL};
use crate::pack::{hpack, hpack_natural, EXACTLY};
use crate::parse::{AtomId, ParseMode};
use crate::spacing::scale_permille;

/// A line of a display environment: a row (its cells, its tag, its source row) or an \intertext.
enum DisplayLine {
    Row {
        cells: Vec<Vec<AtomId>>,
        tag: Option<AtomId>,
        r: usize,
    },
    Text(AtomId),
}

impl<'a> Adapter<'a> {
    /// The editor has no line width: where amsmath spreads a display over \displaywidth the display is set as in
    /// an article's \textwidth at 10pt (345pt).
    pub fn display_width(&self) -> i64 {
        345 * PT
    }

    /// amsmath \mintagsep: .5\fontdimen6\textfont2
    pub fn min_tag_sep(&self) -> i64 {
        let quad = self
            .eng
            .fams
            .get(&2)
            .and_then(|r| r[0].clone())
            .map_or(0, |f| f.param(6));
        tex_scale(".5", quad)
    }

    /// \jot, times the user's row spacing
    pub fn jot(&self) -> i64 {
        scale_permille(3 * PT, self.eng.align_row_sep)
    }

    /// amsmath \tagform@ / \maketag@@@: \hbox{\normalfont (#1)}, or #1 for \tag*.
    pub fn tag_box(&self, a: AtomId, ctx: Ctx) -> BoxNode {
        let tag = tg(a);
        // \ignorespaces #1\unskip
        let body_atoms = self.body(a).unwrap_or(&[]);
        let body = self.text_mode_box(Some(&trim_text(self.tree, body_atoms, true)), ctx, tag);
        if let Some(Structure::Tag { parens: false }) = self.kind_of(a) {
            return hpack_natural(vec![Node::Box(self.ams_strut(a)), Node::Box(body)], tag);
        }
        let style_of = body_atoms
            .iter()
            .copied()
            .find(|&x| self.mode(x) == ParseMode::Text);
        let paren = |ch: char| {
            let mut b = self.text_chars_box(&[ch], style_of, 0, tag);
            for n in &mut b.list {
                set_tag(n, tag);
            }
            b.tag = tag;
            Node::Box(b)
        };
        hpack_natural(
            vec![
                Node::Box(self.ams_strut(a)),
                paren('('),
                Node::Box(body),
                paren(')'),
            ],
            tag,
        )
    }

    /// A display's single line with its \tag (amsmath \calc@shift@gather, tags on the right).
    pub fn tagged_display(&self, atoms: &[AtomId], tag: AtomId, ctx: Ctx) -> MItem {
        let mut list = vec![style_item(DISPLAY_STYLE, None)];
        list.extend(self.list(Some(atoms), ctx));
        let f = self.cell_formula(list, tag);
        let tb = self.tag_box(tag, ctx);
        let mut line = self.gather_lines(vec![(f, Some(tb))]);
        noad_item(self.box_noad(line.remove(0), None))
    }

    /// gather / equation lines: each centred in the display width, its tag at the right end (amsmath
    /// \calc@shift@gather, \place@tag@gather). Without tags the lines are centred on the widest.
    pub fn gather_lines(&self, lines: Vec<(Vec<Node>, Option<BoxNode>)>) -> Vec<BoxNode> {
        let hfil = || glue_item(glue5(0, PT, 1, 0, 0), NORMAL, None);
        let widths: Vec<i64> = lines
            .iter()
            .map(|(l, _)| hpack_natural(l.clone(), None).width)
            .collect();
        let tagged = lines.iter().any(|(_, t)| t.is_some());
        let sep = self.min_tag_sep();
        let mut d = widths.iter().copied().max().unwrap_or(0).max(0);
        if tagged {
            d = lines
                .iter()
                .enumerate()
                .map(|(i, (_, t))| widths[i] + t.as_ref().map_or(0, |t| 2 * sep + t.width))
                .fold(self.display_width(), i64::max);
        }
        lines
            .into_iter()
            .enumerate()
            .map(|(i, (list, t))| {
                if !tagged {
                    let mut l = vec![hfil()];
                    l.extend(list);
                    l.push(hfil());
                    return hpack(l, d, EXACTLY, None);
                }
                let mut shift = d - widths[i];
                if let Some(t) = &t {
                    if shift < 4 * t.width {
                        shift -= t.width;
                    }
                }
                let shift = div(shift, 2).max(0);
                let mut l = vec![new_kern(shift, None)];
                l.extend(list);
                l.push(hfil());
                if let Some(t) = t {
                    l.push(Node::Box(t));
                }
                hpack(l, d, EXACTLY, None)
            })
            .collect()
    }

    /// The lines of a display environment: its rows split at \intertext, each row's \tag taken out.
    fn display_lines(&self, a: AtomId) -> Vec<DisplayLine> {
        let mut out = Vec::new();
        let rows = self.array_of(a).map_or(&[][..], |d| d.rows.as_slice());
        for (r, row) in rows.iter().enumerate() {
            let cells = self.row_cells(row);
            if self.drops_row(a, &cells, r, rows.len()) {
                continue;
            }
            let mut cur: Vec<Vec<AtomId>> = Vec::new();
            let mut tag: Option<AtomId> = None;
            for cell in &cells {
                let mut part: Vec<AtomId> = Vec::new();
                for &x in cell {
                    if is_intertext_atom(self.tree, x) {
                        // amsmath: \ifvmode\else\\\@empty\fi \noalign{...}: it ends the row it stands in
                        let mut with = cur.clone();
                        with.push(part.clone());
                        if !self.blank(&with) || tag.is_some() {
                            out.push(DisplayLine::Row {
                                cells: with,
                                tag,
                                r,
                            });
                            cur = Vec::new();
                            part = Vec::new();
                            tag = None;
                        }
                        out.push(DisplayLine::Text(x));
                    } else if is_tag_atom(self.tree, x) {
                        tag = tag.or(Some(x));
                    } else {
                        part.push(x);
                    }
                }
                cur.push(part);
            }
            out.push(DisplayLine::Row { cells: cur, tag, r });
        }
        out
    }

    /// \intertext / \shortintertext: the text between \abovedisplayskip-sized gaps.
    fn intertext(&self, x: AtomId, ctx: Ctx, lineskiplimit: i64, v: &mut VList) {
        let short = matches!(self.kind_of(x), Some(Structure::Intertext { short: true }));
        let skip = if short { 3 * PT } else { 10 * PT };
        v.append(self.hskip(skip - lineskiplimit, x));
        let text = self.text_mode_box(self.body(x), ctx, tg(x));
        v.append_box(hpack_natural(vec![Node::Box(text)], tg(x)));
        v.append(self.hskip(skip - lineskiplimit, x));
    }

    /// amsmath's top-level displays (align, flalign, alignat, gather, multline, equation) and LaTeX's eqnarray,
    /// laid out as a \vcenter: the editor's display is the formula itself.
    pub fn display_env(&self, a: AtomId, kind: Rows, ctx: Ctx) -> Vec<MItem> {
        let atag = tg(a);
        let lines = self.display_lines(a);
        let jot = self.jot();
        let nrows = self.array_of(a).map_or(0, |d| d.rows.len());
        let gap_after = |r: usize| if r + 1 < nrows { self.row_gap(a, r) } else { 0 };
        let display = |list: Vec<MItem>| {
            let group = noad_item(self.group_noad(list, atag));
            self.cell_formula(vec![style_item(DISPLAY_STYLE, atag), group], a)
        };
        let last_row = lines
            .iter()
            .rposition(|l| matches!(l, DisplayLine::Row { .. }));
        let empty_ord = || {
            let mut e = new_noad(ORD_NOAD, atag);
            e.nucleus = mlist_field(Vec::new());
            noad_item(e)
        };
        if matches!(
            kind,
            Rows::Gather { .. } | Rows::Equation { .. } | Rows::One { .. } | Rows::Multline
        ) {
            // one column: each line set to the display's width
            let multline = kind == Rows::Multline;
            let gap = 10 * PT; // \multlinegap, \multlinetaggap
            let rows: Vec<(&Vec<Vec<AtomId>>, Option<AtomId>)> = lines
                .iter()
                .filter_map(|l| match l {
                    DisplayLine::Row { cells, tag, .. } => Some((cells, *tag)),
                    DisplayLine::Text(_) => None,
                })
                .collect();
            // multline: the tag goes on the last line, wherever it was given
            let multline_tag = if multline {
                rows.iter().find_map(|(_, t)| *t)
            } else {
                None
            };
            let count = rows.len();
            let sets: Vec<(Vec<Node>, Option<BoxNode>)> = rows
                .iter()
                .enumerate()
                .map(|(i, (cells, tag))| {
                    let cell: Vec<AtomId> = cells.iter().flatten().copied().collect();
                    if !multline {
                        let t = tag.map(|t| self.tag_box(t, ctx));
                        let mut list = vec![Node::Box(self.ams_strut(a))];
                        list.extend(display(self.list(Some(&cell), ctx)));
                        return (list, t);
                    }
                    let mut items = vec![style_item(DISPLAY_STYLE, atag), empty_ord()];
                    items.extend(self.list(Some(&cell), ctx));
                    let f = self.cell_formula(items, a);
                    let (first, last) = (i == 0, i + 1 == count);
                    let t = if last {
                        multline_tag.map(|t| self.tag_box(t, ctx))
                    } else {
                        None
                    };
                    let has_tag = t.is_some();
                    let mut list = vec![
                        if first {
                            new_kern(gap, None)
                        } else {
                            self.hfil(a)
                        },
                        Node::Box(self.ams_strut(a)),
                    ];
                    list.extend(f);
                    if last {
                        list.push(new_kern(gap, None));
                        if let Some(t) = t {
                            list.push(Node::Box(t));
                        }
                    } else {
                        list.push(self.hfil(a));
                    }
                    if first && last {
                        let at = list.len() - if has_tag { 2 } else { 1 };
                        list.insert(at, self.hfil(a));
                    }
                    (list, None)
                })
                .collect();
            let boxes: Vec<BoxNode> = if multline {
                let d = sets
                    .iter()
                    .map(|(l, _)| hpack_natural(l.clone(), None).width)
                    .fold(self.display_width(), i64::max);
                sets.into_iter()
                    .map(|(l, _)| hpack(l, d, EXACTLY, atag))
                    .collect()
            } else {
                self.gather_lines(sets)
            };
            let mut v = VList::new(self.spread_params(), atag);
            let mut boxes = boxes.into_iter();
            for (k, l) in lines.iter().enumerate() {
                match l {
                    DisplayLine::Text(x) => self.intertext(*x, ctx, jot, &mut v),
                    DisplayLine::Row { r, .. } => {
                        let Some(mut b) = boxes.next() else { continue };
                        b.tag = None;
                        v.append_box(b);
                        let g = if Some(k) == last_row {
                            0
                        } else {
                            gap_after(*r)
                        };
                        if g != 0 {
                            v.append(self.hskip(g, a));
                        }
                    }
                }
            }
            return vec![noad_item(self.positioned(self.display_box(v), a))];
        }
        // column pairs (align, flalign, alignat) or eqnarray's three columns
        let eqnarray = kind == Rows::Eqnarray;
        let minalignsep = 10 * PT;
        let acs = scale_permille(5 * PT, self.eng.array_col_sep); // \arraycolsep
        let mut rows: Vec<(Option<AtomId>, Vec<Vec<Node>>)> = Vec::new();
        for l in &lines {
            let DisplayLine::Row { cells, tag, .. } = l else {
                continue;
            };
            let cells = cells
                .iter()
                .enumerate()
                .map(|(j, cell)| {
                    if eqnarray {
                        if j == 0 {
                            let mut c = vec![self.hfil(a)];
                            c.extend(display(self.list(Some(cell), ctx)));
                            return c;
                        }
                        let f = if j == 1 {
                            self.cell_formula(
                                vec![noad_item(self.group_noad(self.list(Some(cell), ctx), atag))],
                                a,
                            )
                        } else {
                            display(self.list(Some(cell), ctx))
                        };
                        let mut c = vec![self.hskip(2 * acs, a)];
                        if j == 1 {
                            c.push(self.hfil(a));
                        }
                        c.extend(f);
                        c.push(self.hfil(a));
                        return c;
                    }
                    // \align@preamble: \hfil\strut@$\m@th\displaystyle{##}$ & $\m@th\displaystyle{{}##}$\hfil
                    if j % 2 == 0 {
                        let mut c = vec![self.hfil(a), Node::Box(self.ams_strut(a))];
                        c.extend(display(self.list(Some(cell), ctx)));
                        return c;
                    }
                    let mut list = vec![empty_ord()];
                    list.extend(self.list(Some(cell), ctx));
                    let mut c = display(list);
                    c.push(self.hfil(a));
                    c
                })
                .collect();
            rows.push((*tag, cells));
        }
        let mut fields = rows
            .iter()
            .map(|(_, c)| c.len())
            .fold(if eqnarray { 3 } else { 2 }, usize::max);
        if !eqnarray && fields % 2 == 1 {
            fields += 1;
        }
        for (_, cells) in &mut rows {
            while cells.len() < fields {
                cells.push(Vec::new());
            }
        }
        let mut col_w = vec![0i64; fields];
        for (_, cells) in &rows {
            for (j, c) in cells.iter().enumerate() {
                col_w[j] = col_w[j].max(hpack_natural(c.clone(), None).width);
            }
        }
        let tot: i64 = col_w.iter().sum();
        let tag_boxes: Vec<Option<BoxNode>> = rows
            .iter()
            .map(|(t, _)| t.map(|t| self.tag_box(t, ctx)))
            .collect();
        let tagged = tag_boxes.iter().any(Option::is_some);
        let max_tag = tag_boxes
            .iter()
            .map(|t| t.as_ref().map_or(0, |t| t.width))
            .fold(0, i64::max);
        let sep = self.min_tag_sep();
        let w = self.display_width();
        // amsmath \measure@: \eqnshift@ and \alignsep@ from \displaywidth - \totwidth@
        let pairs = (fields / 2) as i64;
        let mut xat = if matches!(kind, Rows::Align { columns: true, .. }) {
            0
        } else if matches!(
            kind,
            Rows::Align {
                full_width: false,
                ..
            }
        ) {
            1
        } else if pairs < 2 {
            0
        } else {
            2
        };
        if eqnarray {
            xat = 0;
        }
        let (mut eqnshift, mut alignsep) = (0, 0);
        let room = w - tot - if tagged && xat == 2 { max_tag + sep } else { 0 };
        if xat == 0 {
            eqnshift = div(room, 2);
        } else if xat == 1 {
            eqnshift = div(room, pairs + 1);
            alignsep = eqnshift;
        } else {
            alignsep = div(room, pairs - 1);
        }
        if xat != 0 && alignsep < minalignsep {
            alignsep = minalignsep;
            if eqnshift > 0 {
                eqnshift = div(w - tot - (pairs - 1) * alignsep, 2);
            }
        }
        if eqnshift < 0 || !tagged {
            eqnshift = 0;
        }
        let mut tabskips = vec![glue(eqnshift)];
        for j in 0..fields {
            tabskips.push(glue(if !eqnarray && j % 2 == 1 && j + 1 < fields {
                alignsep
            } else {
                0
            }));
        }
        if tagged {
            let body = eqnshift + tot + if eqnarray { 0 } else { (pairs - 1) * alignsep };
            let d = w.max(body + sep + max_tag + if eqnarray { eqnshift } else { 0 });
            tabskips[fields] = glue(d - body - max_tag);
            tabskips.push(glue(0));
        }
        let mut items: Vec<AlignItem> = Vec::new();
        let mut rows = rows.into_iter().zip(tag_boxes);
        for (k, l) in lines.iter().enumerate() {
            let r = match l {
                DisplayLine::Text(x) => {
                    let x = *x;
                    let lim = if eqnarray { 0 } else { jot };
                    items.push(AlignItem::Noalign(Box::new(move |v: &mut VList| {
                        self.intertext(x, ctx, lim, v)
                    })));
                    continue;
                }
                DisplayLine::Row { r, .. } => *r,
            };
            let Some(((_, mut cells), tag)) = rows.next() else {
                continue;
            };
            if tagged {
                cells.push(match tag {
                    Some(t) => vec![self.hfil(a), Node::Box(t)],
                    None => Vec::new(),
                });
            }
            items.push(AlignItem::Row(AlignRow {
                cells,
                tag: atag,
                ..AlignRow::default()
            }));
            let g = if Some(k) == last_row { 0 } else { gap_after(r) };
            // eqnarray: \cr\noalign{\penalty\@eqpen\vskip\jot ...}
            if eqnarray && Some(k) != last_row {
                let n = self.hskip(jot + g, a);
                items.push(AlignItem::Noalign(Box::new(move |v: &mut VList| {
                    v.append(n)
                })));
            } else if g != 0 {
                let n = self.hskip(g, a);
                items.push(AlignItem::Noalign(Box::new(move |v: &mut VList| {
                    v.append(n)
                })));
            }
        }
        let params = if eqnarray {
            VParams {
                baselineskip: glue(12 * PT),
                lineskip: glue(PT),
                lineskiplimit: 0,
            }
        } else {
            self.spread_params()
        };
        let mut v = VList::new(params, atag);
        halign(items, &tabskips, &mut v, atag);
        vec![noad_item(self.positioned(self.display_box(v), a))]
    }

    pub fn display_box(&self, v: VList) -> BoxNode {
        let mut b = self.vbox(v.items, v.tag);
        b.role = Some("array");
        b
    }

    /// amsmath \ams@start@box: \vtop for [t], \vbox for [b], else \vcenter.
    pub fn positioned(&self, b: BoxNode, a: AtomId) -> Noad {
        let args = self
            .array_of(a)
            .and_then(|d| d.environment_arguments.as_deref())
            .unwrap_or("");
        let pos = args
            .strip_prefix('[')
            .map(str::trim_start)
            .and_then(|r| {
                r.chars()
                    .next()
                    .filter(|c| *c == 't' || *c == 'b')
                    .map(|c| (c, &r[1..]))
            })
            .filter(|(_, r)| r.trim_start().starts_with(']'))
            .map(|(c, _)| c);
        match pos {
            Some('t') => self.box_noad(self.vtop(b), tg(a)),
            Some(_) => self.box_noad(b, tg(a)),
            None => {
                let mut vc = new_noad(VCENTER_NOAD, tg(a));
                vc.nucleus = box_field(b);
                vc
            }
        }
    }

    /// mathtools \MT_start_cases:nnnn (dcases, rcases, cases*, ...):
    /// \left#4 \vcenter{\spread@equation \ialign{\strut@#2 & #1\strut@ #3}} \right#5
    pub fn mathtools_cases(
        &self,
        a: AtomId,
        right: bool,
        display_style: bool,
        text: bool,
        ctx: Ctx,
    ) -> Vec<MItem> {
        let tag = tg(a);
        let rows = self.array_of(a).map_or(&[][..], |d| d.rows.as_slice());
        let mut items: Vec<AlignItem> = Vec::new();
        let quad = self.text_roman().param(6);
        let formula = |cell: &[AtomId]| {
            let mut list = if display_style {
                vec![style_item(DISPLAY_STYLE, tag)]
            } else {
                Vec::new()
            };
            list.extend(self.list(Some(cell), ctx));
            self.cell_formula(list, a)
        };
        for (r, row) in rows.iter().enumerate() {
            let cells = self.row_cells(row);
            if self.drops_row(a, &cells, r, rows.len()) {
                continue;
            }
            let lists = cells
                .iter()
                .take(2)
                .enumerate()
                .map(|(j, cell)| {
                    if j == 0 {
                        let mut l = vec![Node::Box(self.ams_strut(a))];
                        l.extend(formula(cell));
                        l.push(self.hfil(a));
                        return l;
                    }
                    let mut l = vec![self.hskip(quad, a), Node::Box(self.ams_strut(a))];
                    if text {
                        let trimmed = trim_text(self.tree, cell, false);
                        l.push(Node::Box(self.text_mode_box(Some(&trimmed), ctx, tag)));
                    } else {
                        l.extend(formula(cell));
                    }
                    l.push(self.hfil(a));
                    l
                })
                .collect();
            items.push(AlignItem::Row(AlignRow {
                cells: lists,
                tag,
                ..AlignRow::default()
            }));
            let gap = self.row_gap(a, r);
            if gap != 0 && r + 1 < rows.len() {
                let n = self.hskip(gap, a);
                items.push(AlignItem::Noalign(Box::new(move |v: &mut VList| {
                    v.append(n)
                })));
            }
        }
        let mut v = VList::new(self.spread_params(), tag);
        halign(items, &[glue(0)], &mut v, tag);
        let mut b = self.vbox(v.items, tag);
        b.role = Some("array");
        let mut vc = new_noad(VCENTER_NOAD, tag);
        vc.nucleus = box_field(b);
        let vc = vec![noad_item(vc)];
        vec![noad_item(if right {
            self.left_right_wrap(a, ".", "\\rbrace", vc)
        } else {
            self.left_right_wrap(a, "\\lbrace", ".", vc)
        })]
    }
}

/// Retag a node (the original sets `tag` on every node of a box's list).
fn set_tag(n: &mut Node, tag: crate::nodes::Tag) {
    match n {
        Node::Char { tag: t, .. } | Node::Penalty { tag: t, .. } | Node::Math { tag: t, .. } => {
            *t = tag
        }
        Node::Box(b) => b.tag = tag,
        Node::Rule(r) => r.tag = tag,
        Node::Glue(g) => g.tag = tag,
        Node::Kern(k) => k.tag = tag,
    }
}
