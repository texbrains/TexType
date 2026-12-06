//! Copy, cut and paste (mode-editor.ts onCopy, mode-editor-math.ts onPaste, useRowsPointer.ts, rowEdits.ts): a copy
//! carries the selection (nothing selected: the whole formula) as LaTeX, as text for other programs (the rows'
//! wrappers, bold and ≌/∽ in the user's spelling) and as MathML; a selection across rows also as its rows. A paste of
//! rows inserts rows; LaTeX goes in at the caret (pasted text without its mode switch, in the stored spelling).

use super::{Point, Rows};
use crate::editor::{After, Insertion, Styled};
use crate::source::format::{for_user, format_rows, format_selection, SourceRow};
use crate::source::normalize::{exam_zh_to_stored, stored, without_mode_switch};
use typeset::parse::{AtomType, ParseMode};

/// The clipboard type of a selection across rows: `{"version":1,"lines":[...]}`.
pub const ROWS_TYPE: &str = "application/x-kernel-multiline-latex";

/// What a copy puts on the clipboard: text for other programs, and (a formula, not plain text) its LaTeX, its MathML
/// and, across rows, its rows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Copied {
    pub text: String,
    pub latex: Option<String>,
    pub mathml: Option<String>,
    pub rows: Option<String>,
}

/// What a paste offers, as the clipboard holds it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pasted<'a> {
    pub rows: Option<&'a str>,
    pub latex: Option<&'a str>,
    pub text: Option<&'a str>,
}

impl Rows {
    fn mathml(&self, latex: &str) -> Option<String> {
        typeset::mathml::latex_to_mathml(latex, &self.settings.options).ok()
    }

    /// The selection as the clipboard takes it.
    pub fn copy(&self) -> Copied {
        if let Some((start, end)) = self.across_range().filter(|(s, e)| s.row != e.row) {
            return self.copy_across(start, end);
        }
        let m = &self.rows[self.active].editor.model;
        let (lo, hi) = if m.selection_is_collapsed() {
            (0, m.last_offset())
        } else {
            m.range()
        };
        self.copy_range(self.active, lo, hi)
    }

    /// Every row as the clipboard takes it, whatever is selected (the main window's Copy).
    pub fn copy_all(&self) -> Copied {
        let last = self.rows.len() - 1;
        let end = self.rows[last].editor.model.last_offset();
        if last > 0 {
            return self.copy_across(
                Point { row: 0, offset: 0 },
                Point {
                    row: last,
                    offset: end,
                },
            );
        }
        self.copy_range(0, 0, end)
    }

    /// Stops `lo` to `hi` of a row's formula as the clipboard takes them.
    fn copy_range(&self, row: usize, lo: usize, hi: usize) -> Copied {
        let row = &self.rows[row];
        let m = &row.editor.model;
        let last = m.last_offset();
        let atoms = m.atoms_in(lo, hi);
        let tree = &m.tree;
        // all text, or all of a command being typed: plain text only
        if atoms.iter().all(|&a| tree.atom(a).mode == ParseMode::Text) {
            let text = atoms
                .iter()
                .filter(|&&a| tree.is(a, AtomType::Text))
                .filter_map(|&a| tree.atom(a).value.clone())
                .collect();
            return Copied {
                text,
                ..Copied::default()
            };
        }
        if atoms.iter().all(|&a| tree.atom(a).mode == ParseMode::Latex) {
            let text = (lo + 1..=hi)
                .filter_map(|o| m.at(o))
                .filter_map(|a| tree.atom(a).value.clone())
                .collect();
            return Copied {
                text,
                ..Copied::default()
            };
        }
        // the LaTeX as the row stores it: the whole row's, one atom as it was written, or the atoms written out
        let stored_row = stored(&m.latex(), self.settings.judgment.upright);
        let whole = lo == 0 && hi >= last;
        let latex = match atoms.as_slice() {
            _ if whole => stored_row.clone(),
            [one] if tree.atom(*one).verbatim_latex.is_some() => {
                tree.atom(*one).verbatim_latex.clone().expect("checked")
            }
            _ => m.latex_of(lo, hi, true),
        };
        let source = SourceRow {
            latex: &stored_row,
            mode: row.mode,
            display: row.display,
        };
        let text = for_user(
            &format_selection(&source, &latex, whole, &self.profile),
            self.exam_zh,
        );
        Copied {
            text,
            mathml: self.mathml(&latex),
            latex: Some(latex),
            rows: None,
        }
    }

    fn copy_across(&self, start: Point, end: Point) -> Copied {
        let upright = self.settings.judgment.upright;
        let lines: Vec<String> = (start.row..=end.row)
            .map(|i| {
                let m = &self.rows[i].editor.model;
                let lo = if i == start.row { start.offset } else { 0 };
                let hi = if i == end.row {
                    end.offset
                } else {
                    m.last_offset()
                };
                stored(&m.latex_of(lo, hi, true), upright)
            })
            .collect();
        let sources: Vec<SourceRow> = lines
            .iter()
            .zip(&self.rows[start.row..=end.row])
            .map(|(latex, row)| SourceRow {
                latex,
                mode: row.mode,
                display: row.display,
            })
            .collect();
        let text = for_user(&format_rows(&sources, &self.profile), self.exam_zh);
        let aligned: Vec<String> = lines.iter().map(|l| format!("&{l}")).collect();
        let mathml = self.mathml(&format!(
            "\\begin{{aligned}}{}\\end{{aligned}}",
            aligned.join("\\\\")
        ));
        Copied {
            text,
            latex: Some(lines.join("\n")),
            mathml,
            rows: Some(format!(
                "{{\"version\":1,\"lines\":{}}}",
                serde_json::to_string(&lines).expect("strings")
            )),
        }
    }

    /// Cut: the copy, then the selection deleted (across rows its rows joined).
    pub fn cut(&mut self) -> Copied {
        let copied = self.copy();
        if self.across.is_some() {
            self.delete_across();
        } else if !self.active_editor().model.selection_is_collapsed() {
            self.edit(|e| {
                let (lo, hi) = e.model.range();
                e.model.delete_atoms(lo, hi);
                e.relayout();
            });
        }
        copied
    }

    /// A paste: rows (two or more) as rows, else the LaTeX, else the text as LaTeX.
    pub fn paste(&mut self, pasted: Pasted) {
        let rows: Option<Vec<String>> = pasted.rows.and_then(|json| {
            let value: serde_json::Value = serde_json::from_str(json).ok()?;
            let lines: Vec<String> = value["lines"]
                .as_array()?
                .iter()
                .filter_map(|l| l.as_str().map(str::to_string))
                .collect();
            (lines.len() > 1).then_some(lines)
        });
        if let Some(lines) = rows {
            self.insert_rows(&lines);
            return;
        }
        let latex = match (pasted.latex.filter(|l| !l.is_empty()), pasted.text) {
            (Some(latex), _) => without_mode_switch(latex).to_string(),
            // text from outside is LaTeX the user wrote, in their spelling
            (None, Some(text)) if !text.is_empty() => {
                let text = without_mode_switch(text);
                if self.exam_zh {
                    exam_zh_to_stored(text)
                } else {
                    text.to_string()
                }
            }
            _ => return,
        };
        self.edit(|e| {
            e.insert(
                &latex,
                Insertion::ReplaceSelection,
                After::Placeholder,
                Styled::Preserve,
            );
            e.judge_pasted();
            e.relayout();
        });
    }

    /// Several rows put in at the selection (insertMultipleLatexRowsAt): the first joins the text before it, the last
    /// the text after it (the caret before that text); a selection across rows is replaced whole. One step.
    pub fn insert_rows(&mut self, values: &[String]) {
        let (first_value, last_value) = match values {
            [first, .., last] => (first, last),
            _ => return,
        };
        self.history.commit();
        let before = self.state();
        let (start, end) = self.across_range().unwrap_or_else(|| {
            let (lo, hi) = self.active_editor().model.range();
            (
                Point {
                    row: self.active,
                    offset: lo,
                },
                Point {
                    row: self.active,
                    offset: hi,
                },
            )
        });
        let upright = self.settings.judgment.upright;
        let prefix = self.rows[start.row]
            .editor
            .model
            .latex_of(0, start.offset, true);
        let suffix = {
            let m = &self.rows[end.row].editor.model;
            m.latex_of(end.offset, m.last_offset(), true)
        };
        let joined = |rows: &Rows, value: &str, at_start: bool, part: &str| -> (String, usize) {
            let mut e = rows.new_editor(value).expect("a pasted row parses");
            let caret = e.model.last_offset();
            if !part.is_empty() {
                let stop = if at_start { 0 } else { caret };
                e.model.set_selection(stop, stop);
                e.insert(
                    part,
                    Insertion::ReplaceSelection,
                    After::After,
                    Styled::Preserve,
                );
            }
            (stored(&e.model.latex(), upright), caret)
        };
        let (first, _) = joined(self, first_value, true, &prefix);
        let (last, caret) = joined(self, last_value, false, &suffix);
        self.across = None;
        self.rows.drain(start.row + 1..=end.row);
        self.rows[start.row]
            .editor
            .replace_value(&first)
            .expect("a pasted row parses");
        let mut at = start.row;
        for value in &values[1..values.len() - 1] {
            let row = self
                .row_like(start.row, &stored(value, upright))
                .expect("a pasted row parses");
            at += 1;
            self.rows.insert(at, row);
        }
        let row = self
            .row_like(start.row, &last)
            .expect("a pasted row parses");
        at += 1;
        self.rows.insert(at, row);
        self.active = at;
        self.caret_at(caret);
        self.push(before);
    }
}
