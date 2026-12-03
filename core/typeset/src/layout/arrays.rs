//! Arrays and matrices: LaTeX's \array (array.sty, arydshln), the matrix environments, cases, tabular, amsmath's
//! aligned, gathered, subarray and smallmatrix. Ported from ui/kernel/src/layout/adapter-arrays.ts.

use super::align::{glue, halign, AlignItem, AlignRow, VList, VParams};
use super::table_rules::{ArrayMarks, Dash, Marks};
use super::tables::{tex_scale, trim_spaces, ArrayPiece, Ctx, BASE_CTX, PT};
use super::{noad_item, style_item, tg, Adapter};
use crate::commands::{Mode, Rows};
use crate::noads::{
    box_field, mlist_field, new_noad, MItem, Noad, DISPLAY_STYLE, INNER_NOAD, LEFT_NOAD, ORD_NOAD,
    RIGHT_NOAD, SCRIPT_STYLE, TEXT_STYLE, VCENTER_NOAD,
};
use crate::nodes::{new_kern, new_null_box, BoxNode, Node, RuleNode};
use crate::pack::{hpack, hpack_natural, EXACTLY};
use crate::parse::atoms::array::{array_data, ArrayData, CellWrapper};
use crate::parse::types::{ColumnFormat, GapValue};
use crate::parse::{AtomId, AtomType, BranchName};
use crate::spacing::scale_permille;
use std::cell::RefCell;
use std::rc::Rc;

impl<'a> Adapter<'a> {
    pub fn array_of(&self, a: AtomId) -> Option<&'a ArrayData> {
        array_data(self.tree, a)
    }

    /// A row's cells (a column a \multicolumn covers has no cell: empty here).
    pub fn row_cells(&self, row: &[Option<Vec<AtomId>>]) -> Vec<Vec<AtomId>> {
        row.iter().map(|c| c.clone().unwrap_or_default()).collect()
    }

    fn array_rows(&self, a: AtomId) -> &'a [Vec<Option<Vec<AtomId>>>] {
        self.array_of(a).map_or(&[], |d| d.rows.as_slice())
    }

    /// LaTeX's \array (array.sty's \@array; arydshln's dashed rules): the \vcenter noad. `tabular`: its cells are
    /// text and \tabcolsep apart.
    pub fn latex_array(
        &self,
        a: AtomId,
        spec: &str,
        arraystretch: &str,
        ctx: Ctx,
        cell_style: Option<i64>,
        tabular: bool,
    ) -> Noad {
        let tag = tg(a);
        let data = self.array_of(a);
        let cols = self.mkpream(spec);
        let params = self.array_params.borrow().clone();
        let (sh, sd) = self.strut_dims();
        // \arraystretch, times the user's row spacing
        let ar_h = scale_permille(
            tex_scale(arraystretch, sh + params.extrarowheight.unwrap_or(0)),
            self.eng.array_row_sep,
        );
        let ar_d = scale_permille(tex_scale(arraystretch, sd), self.eng.array_row_sep);
        let colsep = if tabular {
            params.tabcolsep.unwrap_or(6 * PT)
        } else {
            scale_permille(params.colsep.unwrap_or(5 * PT), self.eng.array_col_sep)
        };
        let gaps: Vec<Vec<AtomId>> = data
            .map(|d| {
                d.col_format
                    .iter()
                    .filter_map(|c| match c {
                        ColumnFormat::Gap(GapValue::Atoms(atoms)) => Some(atoms.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let rw = self.rule_width();
        let mut items: Vec<AlignItem> = Vec::new();
        let marks: Marks = Rc::new(RefCell::new(ArrayMarks::default()));
        let mut dashes: Vec<Dash> = Vec::new();
        let rows = self.array_rows(a);
        let empty_rules: Vec<String> = Vec::new();
        let rules = |r: usize| {
            data.and_then(|d| d.row_rules.get(r))
                .unwrap_or(&empty_rules)
        };
        let bottom = data.map_or(0, |d| d.bottom_rules());
        let strut = || {
            Node::Rule(RuleNode {
                width: 0,
                height: ar_h,
                depth: ar_d,
                tag,
                color: None,
            })
        }; // \@arstrut
        let mut data_rows = 0;
        for (r, row) in rows.iter().enumerate() {
            self.table_rules(rules(r), a, cols.len() as i64, &mut items, &marks);
            let cells = self.row_cells(row);
            if self.drops_row(a, &cells, r, rows.len()) {
                continue;
            }
            let id = data_rows;
            data_rows += 1;
            let n = row.len().min(cols.len());
            let mut lists: Vec<Vec<Node>> = Vec::new();
            let mut spans: Vec<usize> = Vec::new();
            let last_cell = (0..n).rev().find(|&j| row[j].is_some());
            for j in 0..n {
                let Some(cell) = &row[j] else { continue };
                // a \multicolumn spans the columns after it it covers
                let mut span = 1;
                while j + span < n && row[j + span].is_none() {
                    span += 1;
                }
                let empty = Vec::new();
                let wrappers = self.cell_wrappers(cell).unwrap_or(&empty);
                let multicolumn = wrappers.iter().find(|w| {
                    matches!(
                        w,
                        CellWrapper::Multicolumn { .. } | CellWrapper::Hdotsfor { .. }
                    )
                });
                let col = match multicolumn {
                    Some(CellWrapper::Multicolumn { spec, .. }) => {
                        self.mkpream(spec).into_iter().next()
                    }
                    Some(_) => self.mkpream("c").into_iter().next(),
                    None => None,
                }
                .unwrap_or_else(|| cols[j].clone());
                let mut list: Vec<Node> = Vec::new();
                if j == 0 || multicolumn.is_some() {
                    list.push(strut());
                }
                // arydshln draws a column's rules from its edge, \doublerulesep apart
                let mut pieces = |left: bool, ps: &[ArrayPiece], list: &mut Vec<Node>| {
                    let count = ps
                        .iter()
                        .filter(|p| matches!(p, ArrayPiece::Rule(_)))
                        .count();
                    let mut index = 0;
                    for p in ps {
                        let ArrayPiece::Rule(pattern) = p else {
                            list.extend(self.piece(p, a, ctx, colsep, &gaps));
                            continue;
                        };
                        let k = if left { index } else { count - 1 - index };
                        index += 1;
                        let mut holder = new_null_box(tag);
                        holder.width = rw;
                        let side = if left { 'L' } else { 'R' };
                        let edge = if left { j } else { j + span - 1 };
                        dashes.push(Dash {
                            row: id,
                            cell: lists.len(),
                            node: list.len(),
                            key: format!("{side}{edge}:{k}:{pattern}"),
                            pattern: pattern.clone(),
                            offset: if left {
                                -(k as i64) * rw
                            } else {
                                k as i64 * rw
                            },
                        });
                        list.push(Node::Box(holder));
                    }
                };
                pieces(true, &col.pre, &mut list);
                // the cell's formula ($...$; text in a tabular), with the >{...} and <{...} style switches
                let multirow = wrappers
                    .iter()
                    .find(|w| matches!(w, CellWrapper::Multirow { .. }));
                let visible = if tabular {
                    trim_spaces(self.tree, cell)
                } else {
                    cell.clone()
                };
                let content: Vec<MItem> =
                    if let Some(CellWrapper::Hdotsfor { spacing, .. }) = multicolumn {
                        let mut c = self.hdots(spacing.as_deref(), a);
                        c.extend(self.list(Some(&visible), ctx));
                        c
                    } else if let Some(w) = multirow {
                        let formula = self.cell_formula(self.list(Some(&visible), ctx), a);
                        vec![noad_item(
                            self.box_noad(self.multirow_box(w, formula, ar_h, ar_d, a), tag),
                        )]
                    } else {
                        self.list(Some(&visible), ctx)
                    };
                let mut f_items: Vec<MItem> = Vec::new();
                if let Some(s) = cell_style {
                    f_items.push(style_item(s, tag));
                }
                for x in &col.before {
                    f_items.extend(self.decl_style(x, a));
                }
                f_items.extend(content);
                for x in &col.after {
                    f_items.extend(self.decl_style(x, a));
                }
                let formula = self.cell_formula(f_items, a);
                // \\[len]: \do@row@strut in the last cell
                let gap = self.row_gap(a, r);
                let row_strut: Vec<Node> =
                    if Some(j) == last_cell && (r + 1 < rows.len() || bottom > 0) && gap > 0 {
                        vec![Node::Rule(RuleNode {
                            width: 0,
                            height: 0,
                            depth: ar_d + gap,
                            tag,
                            color: None,
                        })]
                    } else {
                        Vec::new()
                    };
                if matches!(col.align, 'p' | 'm' | 'b') {
                    // \@startpbox{w} ... \@finalstrut\@arstrutbox \par \@endpbox\hfil: one line of the paragraph
                    let w = self.dimen(col.width.as_deref()).unwrap_or(0);
                    let mut line = vec![Node::Rule(RuleNode {
                        width: 0,
                        height: ar_h,
                        depth: 0,
                        tag,
                        color: None,
                    })];
                    line.extend(formula);
                    line.push(Node::Rule(RuleNode {
                        width: 0,
                        height: 0,
                        depth: ar_d,
                        tag,
                        color: None,
                    }));
                    line.push(self.hfil(a));
                    let line_box = hpack(line, w, EXACTLY, tag);
                    // m: arydshln's \adl@startmbox, $\vcenter{...}$
                    let pbox = if col.align == 'm' {
                        let mut vc = new_noad(VCENTER_NOAD, tag);
                        vc.nucleus = box_field(self.vbox(vec![Node::Box(line_box)], tag));
                        self.math_box(vec![noad_item(vc)], TEXT_STYLE, tag)
                    } else {
                        line_box
                    };
                    list.push(Node::Box(pbox));
                    list.extend(row_strut);
                    list.push(self.hfil(a));
                } else {
                    if col.align != 'l' {
                        list.push(self.hfil(a));
                    }
                    list.extend(formula);
                    list.extend(row_strut);
                    if col.align != 'r' {
                        list.push(self.hfil(a));
                    }
                }
                pieces(false, &col.post, &mut list);
                lists.push(list);
                spans.push(span);
            }
            items.push(AlignItem::Row(AlignRow {
                cells: lists,
                spans: Some(spans),
                tag,
                data: true,
                connect: false,
                id,
            }));
            let gap = self.row_gap(a, r);
            if gap < 0 && (r + 1 < rows.len() || bottom > 0) {
                items.push(self.vskip_noalign(gap, a, &marks, Some(false)));
            }
        }
        // the rules under the last row's \\
        self.table_rules(rules(rows.len()), a, cols.len() as i64, &mut items, &marks);
        let mut v = VList::new(
            VParams {
                baselineskip: glue(0),
                lineskip: glue(0),
                lineskiplimit: 0,
            },
            tag,
        );
        let places = halign(items, &[glue(0)], &mut v, tag);
        if !dashes.is_empty() {
            self.dash_columns(&mut v, &places, &marks.borrow(), &dashes, rw, a);
        }
        let mut b = self.vbox(v.items, tag);
        b.role = Some("array");
        let mut vc = new_noad(VCENTER_NOAD, tag);
        vc.nucleus = box_field(b);
        vc
    }

    /// A tabular in text (\text{\begin{tabular}...}): \hbox{$\vcenter{...}$} at a text size.
    pub fn tabular_box(&self, a: AtomId) -> BoxNode {
        let spec = self
            .array_of(a)
            .and_then(|d| d.col_spec.clone())
            .unwrap_or_else(|| "c".into());
        let stretch = self
            .array_params
            .borrow()
            .stretch
            .clone()
            .unwrap_or_else(|| "1".into());
        let arr = self.latex_array(a, &spec, &stretch, BASE_CTX, None, true);
        self.math_box(vec![noad_item(arr)], TEXT_STYLE, tg(a))
    }

    pub fn left_right_wrap(&self, a: AtomId, left: &str, right: &str, body: Vec<MItem>) -> Noad {
        let tag = tg(a);
        let mut l = new_noad(LEFT_NOAD, tag);
        l.delim = Some(self.delimiter(left));
        let mut rr = new_noad(RIGHT_NOAD, tag);
        rr.delim = Some(self.delimiter(right));
        let mut list = vec![noad_item(l)];
        list.extend(body);
        list.push(noad_item(rr));
        let mut inner = new_noad(INNER_NOAD, tag);
        inner.nucleus = mlist_field(list);
        inner
    }

    /// \null: an empty \hbox (an ord noad in math).
    pub fn null_box(&self, a: AtomId) -> Noad {
        self.box_noad(new_null_box(tg(a)), tg(a))
    }

    pub fn array_env(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let data = self.array_of(a);
        let env = data.map_or("matrix", |d| d.environment_name.as_str());
        let environment = crate::commands::environment_of(env);
        let params = self.array_params.borrow().clone();
        let stretch = params.stretch.clone().unwrap_or_else(|| "1".into());
        let acs = scale_permille(params.colsep.unwrap_or(5 * PT), self.eng.array_col_sep); // \arraycolsep
                                                                                           // the matrix's delimiters (`.`: none)
        let delims = |d: (&'static str, &'static str)| Some(d).filter(|d| *d != (".", "."));
        let matrix = |spec: &str, stretch: &str, d: Option<(&str, &str)>| {
            // \env@matrix: \hskip-\arraycolsep \array{*\c@MaxMatrixCols c} ... \endarray\hskip-\arraycolsep
            let body = vec![
                MItem::Node(self.hskip(-acs, a)),
                noad_item(self.latex_array(a, spec, stretch, ctx, None, false)),
                MItem::Node(self.hskip(-acs, a)),
            ];
            match d {
                Some((l, r)) => vec![noad_item(self.left_right_wrap(a, l, r, body))],
                None => body,
            }
        };
        // mathtools' starred matrices: one alignment (`l`, `c`, `r`) for every column, `c` by default
        let starred_align = || {
            let args = data
                .and_then(|d| d.environment_arguments.as_deref())
                .unwrap_or("");
            args.strip_prefix('[')
                .map(str::trim_start)
                .and_then(|r| {
                    r.chars()
                        .next()
                        .filter(|c| "lcr".contains(*c))
                        .map(|c| (c, &r[1..]))
                })
                .filter(|(_, r)| r.trim_start().starts_with(']'))
                .map_or('c', |(c, _)| c)
        };
        // the cells in order, as one list
        let content = || -> Vec<AtomId> {
            self.array_rows(a)
                .iter()
                .flat_map(|row| self.row_cells(row))
                .flatten()
                .collect()
        };
        match environment.map(|e| (e.rows, e.cells)) {
            Some((
                Rows::Matrix {
                    delims: Some(d),
                    starred: false,
                },
                _,
            )) => matrix("*{10}{c}", &stretch, delims(d)),
            // LaTeX's math environment is \(...\): its content in text style
            Some((
                Rows::One {
                    display: false,
                    center: false,
                },
                _,
            )) => {
                let mut list = vec![style_item(TEXT_STYLE, tg(a))];
                list.extend(self.list(Some(&content()), ctx));
                vec![noad_item(self.group_noad(list, tg(a)))]
            }
            // amsmath's subequations only numbers what it holds: its content as it stands
            Some((Rows::Equation { display: false }, _)) => self.list(Some(&content()), ctx),
            Some((
                Rows::Cases {
                    right: false,
                    display: false,
                    text_column: false,
                },
                _,
            )) => {
                // \left\lbrace \def\arraystretch{1.2} \array{@{}l@{\quad}l@{}} ... \right.
                let arr = self.latex_array(a, "@{}l@{\\quad}l@{}", "1.2", ctx, None, false);
                vec![noad_item(self.left_right_wrap(
                    a,
                    "\\lbrace",
                    ".",
                    vec![noad_item(arr)],
                ))]
            }
            Some((
                Rows::Cases {
                    right,
                    display,
                    text_column,
                },
                _,
            )) => self.mathtools_cases(a, right, display, text_column, ctx),
            Some((
                Rows::Matrix {
                    delims: Some(d),
                    starred: true,
                },
                _,
            )) => {
                // mathtools \MT_matrix_begin:N: \hskip-\arraycolsep \array{*\c@MaxMatrixCols #1}
                matrix(&format!("*{{10}}{{{}}}", starred_align()), "1", delims(d))
            }
            Some((Rows::Subarray, _)) => {
                let left = data.is_some_and(|d| {
                    d.col_format.iter().find_map(|c| match c {
                        ColumnFormat::Align(s) if !s.is_empty() => Some(s == "l"),
                        _ => None,
                    }) == Some(true)
                });
                vec![noad_item(self.subarray(
                    a,
                    ctx,
                    if left { 'l' } else { 'c' },
                ))]
            }
            // amsmath's top-level displays and LaTeX's eqnarray, equation and displaymath
            Some((
                rows @ (Rows::Align { inner: false, .. }
                | Rows::Eqnarray
                | Rows::Gather { inner: false }
                | Rows::Multline
                | Rows::Equation { display: true }
                | Rows::One { display: true, .. }),
                _,
            )) => self.display_env(a, rows, ctx),
            Some((Rows::Array, Mode::Math)) => {
                // the column specification as written
                let spec = data.and_then(|d| d.col_spec.clone()).unwrap_or_else(|| {
                    data.map(|d| {
                        d.col_format
                            .iter()
                            .map(|c| match c {
                                ColumnFormat::Align(s) => s.as_str(),
                                ColumnFormat::Separator(s) if s == "solid" => "|",
                                ColumnFormat::Separator(s) if s == "dashed" => ":",
                                _ => "",
                            })
                            .collect()
                    })
                    .unwrap_or_default()
                });
                let spec = if spec.is_empty() {
                    "c".to_string()
                } else {
                    spec
                };
                vec![noad_item(
                    self.latex_array(a, &spec, &stretch, ctx, None, false),
                )]
            }
            Some((Rows::Array, _)) => vec![noad_item(self.box_noad(self.tabular_box(a), tg(a)))],
            Some((Rows::Align { columns, .. }, _)) => self.aligned_env(a, ctx, columns),
            Some((Rows::Split, _)) => self.aligned_env(a, ctx, false),
            Some((Rows::Gather { .. }, _)) => self.gathered_env(a, ctx),
            Some((
                Rows::Matrix {
                    delims: None,
                    starred: false,
                },
                _,
            )) => self.small_matrix_env(a, ctx, 'c'),
            // mathtools' smallmatrix* (\MT_smallmatrix_begin:N)
            Some((
                Rows::Matrix {
                    delims: None,
                    starred: true,
                },
                _,
            )) => self.small_matrix_env(a, ctx, starred_align()),
            // any other (`center`): a plain matrix
            _ => matrix("*{10}{c}", &stretch, None),
        }
    }

    /// amsmath \strut@ box (\strutbox@ with \normallineskiplimit = 0).
    pub fn ams_strut(&self, a: AtomId) -> BoxNode {
        let tag = tg(a);
        let (sh, sd) = self.strut_dims();
        let strut = hpack_natural(
            vec![Node::Rule(RuleNode {
                width: 0,
                height: sh,
                depth: sd,
                tag,
                color: None,
            })],
            tag,
        );
        let vb = self.vbox(vec![new_kern(0, tag), Node::Box(strut)], tag);
        hpack_natural(vec![Node::Box(vb)], tag)
    }

    /// \spread@equation (\openup\jot) applied to LaTeX's 12/1/0pt (\jot = 3pt, times the user's row spacing).
    pub fn spread_params(&self) -> VParams {
        let jot = scale_permille(3 * PT, self.eng.align_row_sep);
        VParams {
            baselineskip: glue(12 * PT + jot),
            lineskip: glue(PT + jot),
            lineskiplimit: jot,
        }
    }

    fn display_formula(&self, items: Vec<MItem>, a: AtomId) -> Vec<Node> {
        let group = noad_item(self.group_noad(items, tg(a)));
        self.cell_formula(vec![style_item(DISPLAY_STYLE, tg(a)), group], a)
    }

    fn empty_ord(&self, a: AtomId) -> MItem {
        let mut empty = new_noad(ORD_NOAD, tg(a));
        empty.nucleus = mlist_field(Vec::new());
        noad_item(empty)
    }

    /// amsmath aligned / alignedat (\start@aligned).
    pub fn aligned_env(&self, a: AtomId, ctx: Ctx, alignedat: bool) -> Vec<MItem> {
        let tag = tg(a);
        let alignsep = if alignedat { 0 } else { 10 * PT }; // \minalignsep
        let rows = self.array_rows(a);
        let mut items: Vec<AlignItem> = Vec::new();
        let mut max_cols = 1;
        for (r, row) in rows.iter().enumerate() {
            let cells = self.row_cells(row);
            if self.drops_row(a, &cells, r, rows.len()) {
                continue;
            }
            // (rows typed without an alignment point are the editor's: pictures have none)
            let mut lists: Vec<Vec<Node>> = cells
                .iter()
                .enumerate()
                .map(|(j, cell)| {
                    if j % 2 == 0 {
                        // &\column@plus \hfil \strut@ $\m@th\displaystyle{##}$ \tabskip\z@skip
                        let mut l = vec![self.hfil(a), Node::Box(self.ams_strut(a))];
                        l.extend(self.display_formula(self.list(Some(cell), ctx), a));
                        l
                    } else {
                        // &\column@plus $\m@th\displaystyle{{}##}$ \hfil \tabskip\alignsep@
                        let mut list = vec![self.empty_ord(a)];
                        list.extend(self.list(Some(cell), ctx));
                        let mut l = self.display_formula(list, a);
                        l.push(self.hfil(a));
                        l
                    }
                })
                .collect();
            // \math@cr@@@aligned: an even number of fields gets "&\kern-\alignsep@"
            if !alignedat && r + 1 < rows.len() && lists.len() % 2 == 0 {
                lists.push(vec![new_kern(-alignsep, tag)]);
            }
            max_cols = max_cols.max(lists.len());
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
        let mut tabskips = vec![glue(0)];
        for j in 0..max_cols {
            tabskips.push(if j % 2 == 0 { glue(0) } else { glue(alignsep) });
        }
        let mut v = VList::new(self.spread_params(), tag);
        halign(items, &tabskips, &mut v, tag);
        let mut b = self.vbox(v.items, tag);
        b.role = Some("array");
        vec![
            noad_item(self.null_box(a)),
            noad_item(self.positioned(b, a)),
        ]
    }

    /// amsmath gathered
    pub fn gathered_env(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let tag = tg(a);
        let rows = self.array_rows(a);
        let mut items: Vec<AlignItem> = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let cells = self.row_cells(row);
            if self.drops_row(a, &cells, r, rows.len()) {
                continue;
            }
            let mut list = vec![style_item(DISPLAY_STYLE, tag)];
            list.extend(self.list(cells.first().map(Vec::as_slice), ctx));
            let mut cell = vec![self.hfil(a), Node::Box(self.ams_strut(a))];
            cell.extend(self.cell_formula(list, a));
            cell.push(self.hfil(a));
            items.push(AlignItem::Row(AlignRow {
                cells: vec![cell],
                tag,
                ..AlignRow::default()
            }));
        }
        let mut v = VList::new(self.spread_params(), tag);
        halign(items, &[glue(0)], &mut v, tag);
        let b = self.vbox(v.items, tag);
        vec![
            noad_item(self.null_box(a)),
            noad_item(self.positioned(b, a)),
        ]
    }

    pub fn find_atom(
        &self,
        atoms: Option<&[AtomId]>,
        pred: &dyn Fn(AtomId) -> bool,
    ) -> Option<AtomId> {
        for &x in atoms.unwrap_or(&[]) {
            if pred(x) {
                return Some(x);
            }
            for b in [BranchName::Body, BranchName::Above, BranchName::Below] {
                if let Some(r) = self.find_atom(self.branch(x, b).map(Vec::as_slice), pred) {
                    return Some(r);
                }
            }
        }
        None
    }

    /// amsmath subarray (used by \substack): script-style rows in a \vcenter.
    pub fn subarray(&self, a: AtomId, ctx: Ctx, align: char) -> Noad {
        let tag = tg(a);
        let script = |f: i64| self.eng.fams.get(&f).and_then(|row| row[1].clone());
        let (Some(sy), Some(ex)) = (script(2), script(3)) else {
            self.fail("TexType layout: no script fonts".into());
            return new_noad(ORD_NOAD, tag);
        };
        let bls = sy.param(10) + sy.param(12);
        let ls = 3 * ex.param(8);
        let rows = self.array_rows(a);
        let mut items: Vec<AlignItem> = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let cells = self.row_cells(row);
            if self.drops_row(a, &cells, r, rows.len()) {
                continue;
            }
            let mut list = vec![style_item(SCRIPT_STYLE, tag)];
            list.extend(self.list(cells.first().map(Vec::as_slice), ctx));
            let mut cell = Vec::new();
            if align == 'c' {
                cell.push(self.hfil(a));
            }
            cell.extend(self.cell_formula(list, a));
            cell.push(self.hfil(a));
            items.push(AlignItem::Row(AlignRow {
                cells: vec![cell],
                tag,
                ..AlignRow::default()
            }));
        }
        let mut v = VList::new(
            VParams {
                baselineskip: glue(bls),
                lineskip: glue(ls),
                lineskiplimit: ls,
            },
            tag,
        );
        halign(items, &[glue(0)], &mut v, tag);
        let mut b = self.vbox(v.items, tag);
        b.role = Some("array");
        let mut vc = new_noad(VCENTER_NOAD, tag);
        vc.nucleus = box_field(b);
        vc
    }

    /// amsmath's smallmatrix, and mathtools' smallmatrix* with its column alignment (`l`, `c`, `r`)
    pub fn small_matrix_env(&self, a: AtomId, ctx: Ctx, align: char) -> Vec<MItem> {
        let tag = tg(a);
        let ex = PT; // \ex@ at 10pt
        let rows = self.array_rows(a);
        let mut items: Vec<AlignItem> = Vec::new();
        let thick = tex_scale(".2777", self.text_roman().param(6));
        for (r, row) in rows.iter().enumerate() {
            let cells = self.row_cells(row);
            if self.drops_row(a, &cells, r, rows.len()) {
                continue;
            }
            let lists = cells
                .iter()
                .enumerate()
                .map(|(j, cell)| {
                    let mut list = vec![style_item(SCRIPT_STYLE, tag)];
                    list.extend(self.list(Some(cell), ctx));
                    let f = self.cell_formula(list, a);
                    let mut l = if j == 0 {
                        Vec::new()
                    } else {
                        vec![new_kern(thick, tag)]
                    };
                    if align != 'l' {
                        l.push(self.hfil(a));
                    }
                    l.extend(f);
                    if align != 'r' {
                        l.push(self.hfil(a));
                    }
                    l
                })
                .collect();
            items.push(AlignItem::Row(AlignRow {
                cells: lists,
                tag,
                ..AlignRow::default()
            }));
        }
        let ls = tex_scale("1.5", ex);
        let mut v = VList::new(
            VParams {
                baselineskip: glue(6 * ex),
                lineskip: glue(ls),
                lineskiplimit: ls,
            },
            tag,
        );
        halign(items, &[glue(0)], &mut v, tag);
        let b = self.vbox(v.items, tag);
        let mut vc = new_noad(VCENTER_NOAD, tag);
        vc.nucleus = box_field(b);
        vec![
            noad_item(self.null_box(a)),
            self.mu_glue(3 * PT, tag),
            noad_item(vc),
            self.mu_glue(3 * PT, tag),
        ]
    }

    /// Whether an atom list is all `first` atoms.
    pub fn blank(&self, cells: &[Vec<AtomId>]) -> bool {
        cells
            .iter()
            .all(|c| c.iter().all(|&x| self.is(x, AtomType::First)))
    }
}
