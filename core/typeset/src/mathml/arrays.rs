//! Environments: one match over the rows kinds (`commands::Rows`), each as MathJax writes it (an `mtable` with
//! its alignment and spacing, between fences where the environment has them).

use super::atoms::delimiter_text;
use super::{El, Writer};
use crate::commands::{Rows, Structure};
use crate::parse::atoms::array::array_data;
use crate::parse::types::ColumnFormat;
use crate::parse::{AtomId, AtomType};

impl<'a> Writer<'a> {
    /// An array atom: its environment's rows.
    pub fn array(&self, a: AtomId) -> El {
        let data = array_data(self.tree, a).expect("an array atom holds its rows");
        let Some(env) = crate::commands::environment_of(&data.environment_name) else {
            return self.table(a, Vec::new(), None);
        };
        match env.rows {
            Rows::One { .. } | Rows::Equation { .. } => {
                let cell = data.rows.first().and_then(|r| r.first()).cloned().flatten();
                El::one(self.list(cell.as_deref()))
            }
            Rows::Matrix { delims, .. } => {
                let mut table = self.table(
                    a,
                    vec![("columnspacing", "1em"), ("rowspacing", "4pt")],
                    None,
                );
                let (left, right) = match delims {
                    Some((l, r)) => (delimiter_text(l), delimiter_text(r)),
                    None => {
                        table.attrs = vec![
                            ("data-mjx-smallmatrix", "true".into()),
                            ("columnspacing", "0.333em".into()),
                            ("rowspacing", ".2em".into()),
                        ];
                        return El::new("mstyle").attr("scriptlevel", "1").with(vec![table]);
                    }
                };
                // mathtools' starred forms: the columns' alignment
                if let Some(align) = data
                    .environment_arguments
                    .as_deref()
                    .and_then(|c| column_word(c.trim_matches(['[', ']'])))
                {
                    table.set("columnalign", align);
                }
                if left.is_empty() && right.is_empty() {
                    return table;
                }
                fenced(&left, table, &right)
            }
            Rows::Cases { right, display, .. } => {
                let mut attrs = vec![
                    ("columnalign", "left left"),
                    ("columnspacing", "1em"),
                    ("rowspacing", ".2em"),
                ];
                if display {
                    attrs.insert(0, ("displaystyle", "true"));
                }
                let table = self.table(a, attrs, None);
                if right {
                    fenced("", table, "}")
                } else {
                    fenced("{", table, "")
                }
            }
            Rows::Align {
                full_width: true, ..
            } => {
                let pairs = self.columns(a).div_ceil(2);
                let align = vec!["right left"; pairs].join(" center ");
                let width = vec!["auto auto"; pairs].join(" fit ");
                self.table_of(
                    a,
                    vec![
                        ("width", "100%"),
                        ("displaystyle", "true"),
                        ("columnalign", &align),
                        ("columnspacing", "0em"),
                        ("columnwidth", &width),
                        ("rowspacing", "3pt"),
                        ("data-width-includes-label", "true"),
                    ],
                    Some(1),
                    true,
                )
            }
            Rows::Align { columns, .. } => {
                let n = self.columns(a);
                let align: Vec<&str> = (0..n)
                    .map(|i| if i % 2 == 0 { "right" } else { "left" })
                    .collect();
                let spacing: Vec<&str> = (1..n)
                    .map(|i| if i % 2 == 1 || columns { "0em" } else { "2em" })
                    .collect();
                let align = align.join(" ");
                let spacing = if spacing.is_empty() {
                    "0em".to_string()
                } else {
                    spacing.join(" ")
                };
                self.table(
                    a,
                    vec![
                        ("displaystyle", "true"),
                        ("columnalign", &align),
                        ("columnspacing", &spacing),
                        ("rowspacing", "3pt"),
                    ],
                    Some(1),
                )
            }
            Rows::Split => self.table(
                a,
                vec![
                    ("displaystyle", "true"),
                    ("columnalign", "right left"),
                    ("columnspacing", "0em"),
                    ("rowspacing", "3pt"),
                ],
                Some(1),
            ),
            Rows::Multline => {
                let mut table = self.table(
                    a,
                    vec![
                        ("displaystyle", "true"),
                        ("rowspacing", ".5em"),
                        ("columnspacing", "100%"),
                        ("width", "100%"),
                        ("framespacing", "1em 0"),
                        ("frame", ""),
                        ("data-width-includes-label", "true"),
                    ],
                    None,
                );
                let last = table.kids.len().saturating_sub(1);
                for (i, row) in table.kids.iter_mut().enumerate() {
                    let align = if i == 0 {
                        Some("left")
                    } else if i == last {
                        Some("right")
                    } else {
                        None
                    };
                    if let (Some(align), Some(cell)) = (align, row.kids.first_mut()) {
                        cell.set("columnalign", align);
                    }
                }
                table
            }
            Rows::Gather { .. } => self.table(
                a,
                vec![
                    ("displaystyle", "true"),
                    ("columnspacing", "1em"),
                    ("rowspacing", "3pt"),
                ],
                None,
            ),
            Rows::Eqnarray => self.table(
                a,
                vec![
                    ("displaystyle", "true"),
                    ("columnalign", "right center left"),
                    ("columnspacing", "0em 0.278em"),
                    ("rowspacing", "3pt"),
                ],
                Some(1),
            ),
            Rows::Subarray => {
                let align = column_align(&data.col_format);
                let table = self.table(
                    a,
                    vec![
                        ("columnalign", &align),
                        ("columnspacing", "0em"),
                        ("rowspacing", "0.1em"),
                    ],
                    None,
                );
                El::new("mstyle").attr("scriptlevel", "1").with(vec![table])
            }
            Rows::Array => {
                let align = column_align(&data.col_format);
                let lines = column_lines(&data.col_format);
                let solid = |r: &Vec<String>| !r.is_empty();
                let inner: Vec<&str> = (1..data.rows.len())
                    .map(|i| {
                        if data.row_rules.get(i).is_some_and(solid) {
                            "solid"
                        } else {
                            "none"
                        }
                    })
                    .collect();
                let bar = |c: Option<&ColumnFormat>| matches!(c, Some(ColumnFormat::Separator(s)) if s == "solid");
                let sides = [
                    ("left", bar(data.col_format.first())),
                    ("right", bar(data.col_format.last())),
                    ("top", data.row_rules.first().is_some_and(solid)),
                    (
                        "bottom",
                        data.row_rules.len() > data.rows.len()
                            && data.row_rules.last().is_some_and(solid),
                    ),
                ];
                let mut attrs = vec![
                    ("columnalign", align.as_str()),
                    ("columnspacing", "1em"),
                    ("rowspacing", "4pt"),
                ];
                if lines.contains("solid") {
                    attrs.push(("columnlines", lines.as_str()));
                }
                let inner = inner.join(" ");
                let ruled = data.row_rules.iter().any(solid);
                if ruled {
                    attrs.push(("rowlines", inner.as_str()));
                }
                let framed = sides.iter().all(|(_, on)| *on);
                let some = sides.iter().any(|(_, on)| *on);
                if framed {
                    attrs.push(("frame", "solid"));
                } else if some {
                    attrs.push(("frame", ""));
                }
                let table = self.table(a, attrs, None);
                if framed || !some {
                    return table;
                }
                let notation: Vec<&str> = sides
                    .iter()
                    .filter(|(_, on)| *on)
                    .map(|(n, _)| *n)
                    .collect();
                El::new("menclose")
                    .attr("notation", notation.join(" "))
                    .attr("data-padding", "0")
                    .with(vec![table])
            }
        }
    }

    /// The number of columns of an array's widest row.
    fn columns(&self, a: AtomId) -> usize {
        let data = array_data(self.tree, a).expect("an array atom holds its rows");
        data.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// The rows as `mtr` of `mtd`; `right_cells`: every second column from this one starts with an empty `mi` (the
    /// `{}` amsmath's alignments put before a relation).
    fn table(&self, a: AtomId, attrs: Vec<(&'static str, &str)>, right_cells: Option<usize>) -> El {
        self.table_of(a, attrs, right_cells, false)
    }

    /// `table`; `full_width`: an empty centred column between the pairs (`flalign`).
    fn table_of(
        &self,
        a: AtomId,
        attrs: Vec<(&'static str, &str)>,
        right_cells: Option<usize>,
        full_width: bool,
    ) -> El {
        let data = array_data(self.tree, a).expect("an array atom holds its rows");
        let mut rows = Vec::new();
        for row in &data.rows {
            let mut cells = Vec::new();
            // the cells written: without the cells the row was padded with (placeholders, and empty cells up to
            // the least number of columns or in display lines); a cell written empty counts
            let filled = |j: usize, c: &Vec<AtomId>| {
                let atoms = self.ad.visible(Some(c));
                (atoms.is_empty() && j >= data.min_columns && !data.is_multiline())
                    || atoms
                        .iter()
                        .any(|&x| !self.tree.is(x, AtomType::Placeholder))
            };
            let used = row
                .iter()
                .enumerate()
                .rposition(|(j, c)| c.as_ref().is_some_and(|c| filled(j, c)))
                .map_or(1, |last| last + 1);
            // a row's own \tag: MathJax's labelled row, the label first
            let mut label = None;
            for (j, cell) in row.iter().enumerate().take(used) {
                let Some(cell) = cell else { continue };
                let tag = cell
                    .iter()
                    .copied()
                    .find(|&x| matches!(self.kind_of(x), Some(Structure::Tag { .. })));
                let atoms: Vec<AtomId> = cell.iter().copied().filter(|&x| Some(x) != tag).collect();
                if let (Some(tag), Some(Structure::Tag { parens })) =
                    (tag, tag.and_then(|t| self.kind_of(t)))
                {
                    label = Some(
                        El::new("mtd").with(vec![El::token("mtext", self.tag_text(tag, parens))]),
                    );
                }
                let mut kids = self.list(Some(&atoms));
                // an empty cell stays empty (MathJax's)
                if !kids.is_empty()
                    && right_cells.is_some_and(|first| j >= first && (j - first) % 2 == 0)
                {
                    kids.insert(0, El::token("mi", ""));
                }
                if full_width && j > 0 && j % 2 == 0 {
                    cells.push(El::new("mtd"));
                }
                cells.push(El::new("mtd").with(kids));
            }
            match label {
                Some(label) => {
                    cells.insert(0, label);
                    rows.push(El::new("mlabeledtr").with(cells));
                }
                None => rows.push(El::new("mtr").with(cells)),
            }
        }
        let mut table = El::new("mtable").with(rows);
        for (name, value) in attrs {
            table.set(name, value);
        }
        table
    }
}

/// A table between MathJax's stretchy fences (an empty side is an invisible fence).
fn fenced(left: &str, table: El, right: &str) -> El {
    let fence = |text: &str, class: &'static str| {
        let mo = El::token("mo", text).attr("data-mjx-texclass", class);
        if text.is_empty() {
            mo.attr("fence", "true")
                .attr("stretchy", "true")
                .attr("symmetric", "true")
        } else {
            mo
        }
    };
    El::class_row(
        "INNER",
        vec![fence(left, "OPEN"), table, fence(right, "CLOSE")],
    )
}

/// A column letter as a `columnalign` word.
fn column_word(letter: &str) -> Option<&'static str> {
    match letter {
        "l" => Some("left"),
        "r" => Some("right"),
        "c" => Some("center"),
        _ => None,
    }
}

/// The `columnalign` of a column specification.
fn column_align(columns: &[ColumnFormat]) -> String {
    columns
        .iter()
        .filter_map(|c| match c {
            ColumnFormat::Align(a) => Some(match a.as_str() {
                "l" => "left",
                "r" => "right",
                _ => "center",
            }),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The `columnlines` between the columns of a specification.
fn column_lines(columns: &[ColumnFormat]) -> String {
    let mut lines = Vec::new();
    let mut seen_column = false;
    let mut pending = "none";
    for c in columns {
        match c {
            ColumnFormat::Align(_) => {
                if seen_column {
                    lines.push(pending);
                }
                seen_column = true;
                pending = "none";
            }
            // MathJax draws no dashed rule (arydshln)
            ColumnFormat::Separator(s) if seen_column && s == "solid" => pending = "solid",
            _ => {}
        }
    }
    lines.join(" ")
}
