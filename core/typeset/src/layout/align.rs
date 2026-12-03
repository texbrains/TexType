//! Vertical lists and \halign (tex.web parts 37 and 679), for the boxes that LaTeX builds with alignments: arrays,
//! matrices, cases, \overbrace, ... Ported from ui/kernel/src/layout/align.ts.

use crate::arith::NULL_FLAG;
use crate::nodes::{new_null_box, BoxNode, GlueNode, GlueSpec, Node, RuleNode, Tag, NORMAL};
use crate::pack::{hpack, hpack_natural, EXACTLY};

pub const IGNORE_DEPTH: i64 = -65536000; // -1000pt

#[derive(Clone, Copy)]
pub struct VParams {
    pub baselineskip: GlueSpec,
    pub lineskip: GlueSpec,
    pub lineskiplimit: i64,
}

pub fn glue(width: i64) -> GlueSpec {
    glue5(width, 0, 0, 0, 0)
}

pub fn glue5(
    width: i64,
    stretch: i64,
    stretch_order: usize,
    shrink: i64,
    shrink_order: usize,
) -> GlueSpec {
    GlueSpec {
        width,
        stretch,
        stretch_order,
        shrink,
        shrink_order,
    }
}

/// A glue node of a spec (subtype normal).
pub fn glue_node(spec: GlueSpec, tag: Tag) -> Node {
    Node::Glue(GlueNode {
        spec,
        subtype: NORMAL,
        leader: None,
        tag,
    })
}

fn tabskip(spec: GlueSpec, tag: Tag) -> Node {
    Node::Glue(GlueNode {
        spec,
        subtype: 12,
        leader: None,
        tag,
    })
}

/// An internal vertical list being built, with \prevdepth.
pub struct VList {
    pub items: Vec<Node>,
    pub prev_depth: i64,
    pub params: VParams,
    pub tag: Tag,
}

impl VList {
    pub fn new(params: VParams, tag: Tag) -> VList {
        VList {
            items: Vec::new(),
            prev_depth: IGNORE_DEPTH,
            params,
            tag,
        }
    }

    /// append_to_vlist (tex.web 679); the index of the box in the list
    pub fn append_box(&mut self, b: BoxNode) -> usize {
        if self.prev_depth > IGNORE_DEPTH {
            let d = self.params.baselineskip.width - self.prev_depth - b.height;
            let spec = if d < self.params.lineskiplimit {
                self.params.lineskip
            } else {
                GlueSpec {
                    width: d,
                    ..self.params.baselineskip
                }
            };
            self.items.push(glue_node(spec, self.tag));
        }
        self.prev_depth = b.depth;
        self.items.push(Node::Box(b));
        self.items.len() - 1
    }

    /// \hrule in vertical mode resets \prevdepth.
    pub fn append_rule(&mut self, r: RuleNode) {
        self.items.push(Node::Rule(r));
        self.prev_depth = IGNORE_DEPTH;
    }

    /// kerns and \vskip glue leave \prevdepth alone
    pub fn append(&mut self, n: Node) {
        self.items.push(n);
    }

    pub fn no_interline_skip(&mut self) {
        self.prev_depth = IGNORE_DEPTH;
    }
}

/// One alignment row: the finished horizontal list of each cell (template applied).
#[derive(Default)]
pub struct AlignRow {
    pub cells: Vec<Vec<Node>>,
    /// the columns each cell spans (\span, \multispan); 1 if absent
    pub spans: Option<Vec<usize>>,
    pub tag: Tag,
    /// a row of the array's data (arydshln: dashed column rules cross it)
    pub data: bool,
    /// material arydshln's dashed column rules cross
    pub connect: bool,
    /// the row's number among an array's data rows (arydshln's column rules find their rows by it)
    pub id: usize,
}

impl AlignRow {
    pub fn new(cells: Vec<Vec<Node>>) -> AlignRow {
        AlignRow {
            cells,
            ..AlignRow::default()
        }
    }
}

/// Material between rows (\noalign{...}).
pub type Noalign<'a> = Box<dyn FnOnce(&mut VList) + 'a>;

pub enum AlignItem<'a> {
    Row(AlignRow),
    Noalign(Noalign<'a>),
}

/// A finished row: where its box is in the vertical list, and its flags.
pub struct RowPlace {
    pub index: usize,
    pub data: bool,
    pub connect: bool,
    pub id: usize,
}

struct PendingRow {
    index: usize,
    cells: Vec<(Vec<Node>, Tag, usize, usize)>,
}

/// \halign in internal vertical mode, natural width (no "to"/"spread"). `tabskips[j]` is the tabskip glue before
/// column j+1 (index 0 = left edge). Rows and noalign material are appended to `v`; returns the rows' places.
pub fn halign(
    items: Vec<AlignItem>,
    tabskips: &[GlueSpec],
    v: &mut VList,
    tag: Tag,
) -> Vec<RowPlace> {
    let span_of = |spans: &Option<Vec<usize>>, j: usize| {
        spans
            .as_ref()
            .and_then(|s| s.get(j).copied())
            .unwrap_or(1)
            .max(1)
    };
    let ncols = items
        .iter()
        .map(|it| match it {
            AlignItem::Row(r) => (0..r.cells.len()).map(|j| span_of(&r.spans, j)).sum(),
            AlignItem::Noalign(_) => 0,
        })
        .max()
        .unwrap_or(0);
    let mut col_w: Vec<i64> = vec![NULL_FLAG; ncols];
    // span nodes (tex.web 798): the widest spanned box from column `from` to column `to`
    let mut span_w: Vec<(usize, usize, i64)> = Vec::new();
    let tab = |j: usize| {
        tabskips
            .get(j)
            .or(tabskips.last())
            .copied()
            .unwrap_or(glue(0))
    };
    let mut rows: Vec<(PendingRow, bool, bool, usize)> = Vec::new();
    let start_index = v.items.len();
    for it in items {
        let row = match it {
            AlignItem::Noalign(apply) => {
                apply(v);
                continue;
            }
            AlignItem::Row(r) => r,
        };
        let row_tag = row.tag.or(tag);
        let mut row_list: Vec<Node> = vec![tabskip(tab(0), tag)];
        let mut cells = Vec::new();
        let mut column = 0;
        for (j, cell) in row.cells.into_iter().enumerate() {
            let natural = hpack_natural(cell.clone(), row_tag);
            let span = span_of(&row.spans, j);
            if span == 1 {
                if natural.width > col_w[column] {
                    col_w[column] = natural.width;
                }
            } else {
                span_w.push((column, column + span - 1, natural.width));
            }
            cells.push((cell, natural.tag, column, span));
            column += span;
            row_list.push(Node::Box(natural));
            row_list.push(tabskip(tab(column), tag));
        }
        let row_box = hpack_natural(row_list, row_tag);
        let index = v.append_box(row_box);
        rows.push((PendingRow { index, cells }, row.data, row.connect, row.id));
    }
    // fin_align: final column widths; a column nobody used gets width 0 and its following tabskip is zeroed.
    let mut tabs: Vec<GlueSpec> = (0..=ncols).map(tab).collect();
    for j in 0..ncols {
        if col_w[j] == NULL_FLAG {
            col_w[j] = 0;
            tabs[j + 1] = glue(0);
        }
        // tex.web 801-803: a span from this column needs what this column and its tabskip leave of its width from
        // the next column on (the last column spanned takes the rest)
        let mut rest = Vec::new();
        for &(from, to, width) in &span_w {
            if from != j {
                rest.push((from, to, width));
                continue;
            }
            let width = width - col_w[j] - tabs[j + 1].width;
            if to == j + 1 {
                if width > col_w[j + 1] {
                    col_w[j + 1] = width;
                }
            } else {
                rest.push((j + 1, to, width));
            }
        }
        span_w = rest;
    }
    let mut proto: Vec<Node> = vec![tabskip(tabs[0], None)];
    for j in 0..ncols {
        let mut b = new_null_box(None);
        b.width = col_w[j];
        proto.push(Node::Box(b));
        proto.push(tabskip(tabs[j + 1], None));
    }
    let p = hpack_natural(proto, None);
    // Set the glue in all the unset boxes (rows) of the list
    let mut places = Vec::new();
    for (row, data, connect, id) in rows {
        let Node::Box(q) = &mut v.items[row.index] else {
            continue;
        };
        let mut new_list: Vec<Node> = vec![tabskip(tabs[0], tag)];
        for (list, natural_tag, column, span) in row.cells {
            // a spanned cell is as wide as its columns and the tabskips between them
            let mut w = col_w[column];
            for k in 1..span {
                w += tabs[column + k].width + col_w[column + k];
            }
            let mut r = hpack(list, w, EXACTLY, natural_tag);
            r.height = q.height;
            r.depth = q.depth;
            new_list.push(Node::Box(r));
            new_list.push(tabskip(tabs[column + span], tag));
        }
        q.list = new_list;
        q.width = p.width;
        q.glue_order = p.glue_order;
        q.glue_sign = p.glue_sign;
        q.glue_set = p.glue_set;
        q.shift = 0;
        places.push(RowPlace {
            index: row.index,
            data,
            connect,
            id,
        });
    }
    // Rules with running dimensions extend to the boundaries of the alignment
    for n in &mut v.items[start_index..] {
        if let Node::Rule(r) = n {
            if r.width == NULL_FLAG {
                r.width = p.width;
            }
        }
    }
    places
}
