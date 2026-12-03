//! The rules between an array's rows (\hline, \cline, arydshln's dashed rules, booktabs) and arydshln's dashed
//! column rules. Ported from ui/kernel/src/layout/adapter-arrays.ts.

use super::align::{glue5, AlignItem, AlignRow, RowPlace, VList};
use super::tables::{tex_scale, PT};
use super::{tg, Adapter};
use crate::arith::MAX_DIMEN;
use crate::nodes::{
    new_kern, new_null_box, GlueNode, Leader, Node, RuleNode, Tag, A_LEADERS, FIL, FILL, X_LEADERS,
};
use crate::pack::{hpack_natural, vpackage, EXACTLY};
use crate::parse::AtomId;
use regex::Regex;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("pattern"))
}

/// The material between an array's rows arydshln's dashed column rules cross or stop at (indexes in the
/// vertical list).
#[derive(Default)]
pub struct ArrayMarks {
    pub connect: Vec<usize>,
    pub cut: Vec<usize>,
}

pub type Marks = Rc<RefCell<ArrayMarks>>;

/// An arydshln column rule waiting for its rows: where its holder box is (data row, cell, node), its key,
/// pattern and offset.
pub struct Dash {
    pub row: usize,
    pub cell: usize,
    pub node: usize,
    pub key: String,
    pub pattern: String,
    pub offset: i64,
}

impl<'a> Adapter<'a> {
    /// arydshln's dash pattern ("4pt/2pt"; 4pt each if empty; "solid": none).
    pub fn dash_pattern(&self, pattern: &str) -> (i64, i64) {
        if pattern == "solid" {
            return (0, 0);
        }
        let mut parts = pattern.split('/');
        let (d, g) = (parts.next(), parts.next());
        (
            self.dimen(d).unwrap_or(4 * PT),
            self.dimen(g).unwrap_or(4 * PT),
        )
    }

    /// arydshln's \adl@drawi: a dashed line along a vertical (a vlist `length` long) or horizontal line, rules `rw`
    /// thick. A dash or gap of 0 makes a solid line.
    pub fn dash_line(
        &self,
        pattern: &str,
        vertical: bool,
        rw: i64,
        a: AtomId,
        length: i64,
    ) -> Vec<Node> {
        let tag = tg(a);
        let (d, g) = self.dash_pattern(pattern);
        let rule = |x: i64| {
            Node::Rule(if vertical {
                RuleNode {
                    width: rw,
                    height: x,
                    depth: 0,
                    tag,
                    color: None,
                }
            } else {
                RuleNode {
                    width: x,
                    height: rw,
                    depth: 0,
                    tag,
                    color: None,
                }
            })
        };
        if d <= 0 || g <= 0 {
            if vertical {
                return vec![rule(length)];
            }
            return vec![self.hfill_rule(rw, a)];
        }
        let hd = tex_scale(".5", d);
        let hg = tex_scale(".5", g);
        let unit_list = vec![self.hskip(hg, a), rule(d), self.hskip(hg, a)];
        let unit = if vertical {
            self.vbox(unit_list, tag)
        } else {
            hpack_natural(unit_list, tag)
        };
        let leaders = Node::Glue(GlueNode {
            spec: glue5(0, PT, FIL, PT, FIL),
            subtype: X_LEADERS,
            leader: Some(Box::new(Leader::Box(unit))),
            tag,
        });
        vec![
            rule(hd),
            self.hskip(hg, a),
            leaders,
            self.hskip(hg, a),
            rule(hd),
        ]
    }

    /// \leaders\hrule\@height h\hfill
    pub fn hfill_rule(&self, h: i64, a: AtomId) -> Node {
        let tag = tg(a);
        Node::Glue(GlueNode {
            spec: glue5(0, PT, FILL, 0, 0),
            subtype: A_LEADERS,
            leader: Some(Box::new(Leader::Rule(RuleNode {
                width: 0,
                height: h,
                depth: 0,
                tag,
                color: None,
            }))),
            tag,
        })
    }

    /// booktabs' and LaTeX's rule commands: the name and arguments of `\cmidrule[w](lr){2-3}`.
    pub fn parse_rule(&self, src: Option<&str>) -> (String, Vec<(char, String)>) {
        let Some(src) = src else {
            return (String::new(), Vec::new());
        };
        let s: Vec<char> = src.chars().collect();
        if s.first() != Some(&'\\') || !s.get(1).is_some_and(|c| c.is_ascii_alphabetic()) {
            return (String::new(), Vec::new());
        }
        let mut i = 1;
        while i < s.len() && s[i].is_ascii_alphabetic() {
            i += 1;
        }
        let name: String = s[..i].iter().collect();
        let mut args = Vec::new();
        while i < s.len() {
            let open = s[i];
            let close = match open {
                '[' => ']',
                '(' => ')',
                '{' => '}',
                _ => {
                    i += 1;
                    continue;
                }
            };
            let mut depth = 0;
            let mut j = i + 1;
            while j < s.len() {
                if s[j] == '{' {
                    depth += 1;
                } else if s[j] == '}' && depth > 0 {
                    depth -= 1;
                } else if s[j] == close && depth == 0 {
                    break;
                }
                j += 1;
            }
            args.push((open, s[i + 1..j.min(s.len())].iter().collect()));
            i = j + 1;
        }
        (name, args)
    }

    /// "2-3" of \cline, \cdashline, \cmidrule: the first column and the number of columns, within `ncols`.
    pub fn rule_columns(&self, range: Option<&str>, ncols: i64) -> (i64, i64) {
        static RE: OnceLock<Regex> = OnceLock::new();
        let c = re(&RE, r"^\s*([0-9]+)\s*-\s*([0-9]+)\s*$").captures(range.unwrap_or(""));
        let num = |k: usize, d: i64| c.as_ref().map_or(d, |c| c[k].parse::<i64>().unwrap_or(d));
        let from = num(1, 1).min(ncols).max(1);
        let to = num(2, ncols).min(ncols).max(from);
        (from, to - from + 1)
    }

    /// arydshln's \adl@makevlr: each column rule runs down the rows that have it, through the rules between them,
    /// and stops at a double rule's gap or a row without it; each line goes into the holder box of its first row.
    pub fn dash_columns(
        &self,
        v: &mut VList,
        places: &[RowPlace],
        marks: &ArrayMarks,
        dashes: &[Dash],
        rw: i64,
        a: AtomId,
    ) {
        let tag = tg(a);
        #[derive(Clone, Copy, PartialEq)]
        enum Kind {
            Row,
            Connect,
            Cut,
            None,
        }
        struct Seg {
            kind: Kind,
            top: i64,
            h: i64,
            row: Option<usize>,
            height: i64,
        }
        let mut segs = Vec::new();
        let mut y = 0;
        for (index, n) in v.items.iter().enumerate() {
            let (h, height) = match n {
                Node::Box(b) => (b.height + b.depth, b.height),
                Node::Rule(r) => (r.height + r.depth, r.height),
                Node::Glue(g) => (g.spec.width, 0),
                Node::Kern(k) => (k.width, 0),
                _ => (0, 0),
            };
            let place = places.iter().find(|p| p.index == index);
            let kind = match place {
                Some(p) if p.data => Kind::Row,
                Some(p) if p.connect => Kind::Connect,
                _ if marks.connect.contains(&index) => Kind::Connect,
                _ if marks.cut.contains(&index) => Kind::Cut,
                _ => Kind::None,
            };
            segs.push(Seg {
                kind,
                top: y,
                h,
                row: place.filter(|p| p.data).map(|p| p.id),
                height,
            });
            y += h;
        }
        // the dashes by key (in order of first appearance), each key's by row (a later one for a row wins)
        let mut keys: Vec<(String, Vec<&Dash>)> = Vec::new();
        for d in dashes {
            match keys.iter_mut().find(|(k, _)| *k == d.key) {
                Some((_, list)) => {
                    list.retain(|x| x.row != d.row);
                    list.push(d);
                }
                None => keys.push((d.key.clone(), vec![d])),
            }
        }
        // (top, dash, baseline) of each open line; the lines made, by holder
        let mut lines: Vec<(&Dash, Vec<Node>)> = Vec::new();
        for (_, by_row) in &keys {
            let mut open: Vec<(i64, &Dash, i64)> = Vec::new();
            let mut lastconn = 0;
            macro_rules! emit {
                ($end:expr) => {
                    if let Some((top, d, baseline)) = open.pop() {
                        let length = $end - top;
                        let list = self.dash_line(&d.pattern, true, rw, a, length);
                        let mut line = vpackage(list, length, EXACTLY, MAX_DIMEN, tag)
                            .unwrap_or_else(|e| {
                                self.fail(e);
                                new_null_box(tag)
                            });
                        line.shift = top - baseline + line.height;
                        lines.push((
                            d,
                            vec![
                                new_kern(d.offset, tag),
                                Node::Box(line),
                                new_kern(-d.offset - rw, tag),
                            ],
                        ));
                    }
                };
            }
            for s in &segs {
                match s.kind {
                    Kind::Row => {
                        let d = by_row.iter().find(|d| Some(d.row) == s.row);
                        match d {
                            Some(d) if open.is_empty() => {
                                open.push((s.top - lastconn, d, s.top + s.height))
                            }
                            None => emit!(s.top),
                            _ => {}
                        }
                        lastconn = 0;
                    }
                    Kind::Cut => {
                        emit!(s.top);
                        lastconn = 0;
                    }
                    Kind::Connect => lastconn = s.h,
                    Kind::None => {}
                }
            }
            emit!(y);
        }
        for (d, nodes) in lines {
            let Some(p) = places.iter().find(|p| p.data && p.id == d.row) else {
                continue;
            };
            let Some(Node::Box(row)) = v.items.get_mut(p.index) else {
                continue;
            };
            let Some(Node::Box(cell)) = row.list.get_mut(1 + 2 * d.cell) else {
                continue;
            };
            if let Some(Node::Box(holder)) = cell.list.get_mut(d.node) {
                holder.list.extend(nodes);
            }
        }
    }

    /// The rows a rule-adding helper pushes: a row of \omit'ed cells (the columns before `from` empty, then
    /// `list` over `span` columns).
    pub fn span_row(
        &self,
        from: i64,
        span: i64,
        list: Vec<Node>,
        connect: bool,
        a: AtomId,
    ) -> AlignRow {
        let (cells, spans) = if from > 1 {
            (
                vec![Vec::new(), list],
                vec![(from - 1) as usize, span as usize],
            )
        } else {
            (vec![list], vec![span as usize])
        };
        AlignRow {
            cells,
            spans: Some(spans),
            tag: tg(a),
            connect,
            ..AlignRow::default()
        }
    }

    /// A \noalign of a vertical skip, marked for arydshln.
    pub fn vskip_noalign(
        &self,
        h: i64,
        a: AtomId,
        marks: &Marks,
        cut: Option<bool>,
    ) -> AlignItem<'static> {
        let n = self.hskip(h, a);
        let marks = marks.clone();
        AlignItem::Noalign(Box::new(move |v: &mut VList| {
            match cut {
                Some(true) => marks.borrow_mut().cut.push(v.items.len()),
                Some(false) => marks.borrow_mut().connect.push(v.items.len()),
                None => {}
            }
            v.append(n);
        }))
    }

    /// A \noalign of a \hrule h thick, marked for arydshln.
    pub fn hrule_noalign(&self, h: i64, a: AtomId, marks: &Marks, cut: bool) -> AlignItem<'static> {
        let tag: Tag = tg(a);
        let marks = marks.clone();
        AlignItem::Noalign(Box::new(move |v: &mut VList| {
            let mut m = marks.borrow_mut();
            if cut {
                m.cut.push(v.items.len());
            } else {
                m.connect.push(v.items.len());
            }
            v.append_rule(RuleNode {
                width: -(1 << 30),
                height: h,
                depth: 0,
                tag,
                color: None,
            });
        }))
    }

    /// The rules between two rows, in order: \hline, \cline, arydshln's \hdashline and \cdashline, booktabs' rules
    /// and \addlinespace.
    pub fn table_rules(
        &self,
        rules: &[String],
        a: AtomId,
        ncols: i64,
        items: &mut Vec<AlignItem>,
        marks: &Marks,
    ) {
        let rw = self.rule_width();
        let rm = self.text_roman();
        let em = |f: &str| tex_scale(f, rm.param(6));
        let ex = |f: &str| tex_scale(f, rm.param(5));
        const BOOKTABS: [&str; 6] = [
            "\\toprule",
            "\\midrule",
            "\\bottomrule",
            "\\cmidrule",
            "\\specialrule",
            "\\addlinespace",
        ];
        let mut last_class = 0; // booktabs' \@lastruleclass
        for (i, src) in rules.iter().enumerate() {
            let (name, args) = self.parse_rule(Some(src));
            let next = self.parse_rule(rules.get(i + 1).map(String::as_str)).0;
            let opt = |kind: char, k: usize| {
                args.iter()
                    .filter(|(c, _)| *c == kind)
                    .nth(k)
                    .map(|(_, v)| v.as_str())
            };
            match name.as_str() {
                "\\hline" | "\\hdashline" => {
                    if name == "\\hline" {
                        items.push(self.hrule_noalign(rw, a, marks, false));
                    } else {
                        let dash = self.dash_line(opt('[', 0).unwrap_or(""), false, rw, a, 0);
                        items.push(AlignItem::Row(self.span_row(1, ncols, dash, true, a)));
                    }
                    // \vskip\doublerulesep before a \hline or \hdashline right after it
                    let tail: Vec<char> = src.chars().rev().take(2).collect();
                    let spaced = name == "\\hdashline"
                        && tail.len() == 2
                        && tail[0].is_whitespace()
                        && tail[1] == ']';
                    if (next == "\\hline" || next == "\\hdashline") && !spaced {
                        items.push(self.vskip_noalign(
                            self.double_rule_sep(),
                            a,
                            marks,
                            Some(true),
                        ));
                    }
                }
                "\\cline" | "\\cdashline" => {
                    let (from, span) = self.rule_columns(opt('{', 0), ncols);
                    let list = if name == "\\cline" {
                        vec![self.hfill_rule(rw, a)]
                    } else {
                        self.dash_line(opt('[', 0).unwrap_or(""), false, rw, a, 0)
                    };
                    items.push(AlignItem::Row(self.span_row(from, span, list, false, a)));
                    items.push(self.vskip_noalign(-rw, a, marks, None));
                }
                "\\toprule" | "\\midrule" | "\\bottomrule" | "\\specialrule" | "\\addlinespace" => {
                    let special = name == "\\specialrule";
                    let width = if special {
                        self.dimen(opt('{', 0)).unwrap_or(0)
                    } else {
                        self.dimen(opt('[', 0))
                            .unwrap_or_else(|| match name.as_str() {
                                "\\midrule" => em(".05"),
                                "\\addlinespace" => 0,
                                _ => em(".08"),
                            })
                    };
                    let above = if special {
                        self.dimen(opt('{', 1)).unwrap_or(0)
                    } else if name == "\\toprule" {
                        0
                    } else {
                        ex(".4")
                    };
                    let below = if special {
                        self.dimen(opt('{', 2)).unwrap_or(0)
                    } else if name == "\\bottomrule" {
                        0
                    } else if name == "\\addlinespace" {
                        self.dimen(opt('[', 0)).unwrap_or_else(|| em(".5"))
                    } else {
                        ex(".65")
                    };
                    let this_class = if special || name == "\\addlinespace" {
                        2
                    } else {
                        1
                    };
                    if name != "\\addlinespace" {
                        // \@BTrule
                        if this_class == 2 || last_class == 0 {
                            items.push(self.vskip_noalign(above, a, marks, Some(true)));
                        } else if last_class == 1 {
                            items.push(self.vskip_noalign(
                                self.double_rule_sep(),
                                a,
                                marks,
                                Some(true),
                            ));
                        }
                        items.push(self.hrule_noalign(width, a, marks, true));
                    }
                    // \@BTendrule
                    last_class = if BOOKTABS.contains(&next.as_str()) {
                        this_class
                    } else {
                        0
                    };
                    if last_class != 1 {
                        items.push(self.vskip_noalign(below, a, marks, Some(true)));
                    }
                }
                "\\cmidrule" => {
                    let width = self.dimen(opt('[', 0)).unwrap_or_else(|| em(".03"));
                    let (from, span) = self.rule_columns(opt('{', 0), ncols);
                    // \@setrulekerning: l and r trim by \cmidrulekern (.5em) or the length after them
                    let (mut kl, mut kr) = (0, 0);
                    static RE: OnceLock<Regex> = OnceLock::new();
                    for c in
                        re(&RE, r"([lr])(?:\{([^}]*)\})?").captures_iter(opt('(', 0).unwrap_or(""))
                    {
                        let k = match c.get(2) {
                            Some(m) => self.dimen(Some(m.as_str())).unwrap_or(0),
                            None => em(".5"),
                        };
                        if &c[1] == "l" {
                            kl = k;
                        } else {
                            kr = k;
                        }
                    }
                    if last_class == 0 {
                        items.push(self.vskip_noalign(ex(".4"), a, marks, Some(true)));
                    }
                    let list = vec![
                        self.hskip(kl, a),
                        self.hfill_rule(width, a),
                        new_kern(0, tg(a)),
                        self.hskip(kr, a),
                    ];
                    items.push(AlignItem::Row(self.span_row(from, span, list, false, a)));
                    // \@xcmidrule
                    if next == "\\cmidrule" {
                        items.push(self.vskip_noalign(-width, a, marks, Some(true)));
                        last_class = 1;
                    } else if next == "\\morecmidrules" {
                        items.push(self.vskip_noalign(
                            self.double_rule_sep(),
                            a,
                            marks,
                            Some(true),
                        ));
                        last_class = 1;
                    } else {
                        items.push(self.vskip_noalign(ex(".65"), a, marks, Some(true)));
                        last_class = 0;
                    }
                }
                _ => {}
            }
        }
    }
}
