//! The rows as the LaTeX source view shows them, and the view's text applied to the rows as it is typed
//! (EditorWorkspace.tsx's applySource): a complete draft replaces the rows (rows kept by their place), its applies
//! grouped in the history; an incomplete one previews its completed copy, the rows' own state kept aside until the
//! draft is complete again or the preview ends; a draft that does not read as rows leaves the rows as they are.

use super::{DisplayStyle, Row, RowMode, Rows};
use crate::source::draft::{self, DraftError};
use crate::source::format::{format_rows, indent, SourceRow};
use crate::source::normalize::{exam_zh_to_stored, stored, stored_to_exam_zh};
use crate::source::parse::{parse, ParsedRow};

/// What a draft of the source did to the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceDraft {
    /// complete: the rows are the draft's
    Applied,
    /// not complete: the rows show its preview (read only) until the draft is complete or the preview ends
    Preview(DraftError),
    /// not even a preview: the rows stay as they were, and the window shows the draft's text in their place
    Unclosed(DraftError),
}

impl Rows {
    /// The rows as LaTeX source: each in its wrapper, indented by structure, in the user's spelling; while they
    /// preview a draft, the rows' own.
    pub fn source(&self) -> String {
        let upright = self.settings.judgment.upright;
        let rows: Vec<(String, RowMode, DisplayStyle)> = match &self.preview {
            Some(kept) => kept
                .rows
                .iter()
                .map(|r| (stored(&r.latex, upright), r.mode, r.display))
                .collect(),
            None => self
                .rows
                .iter()
                .map(|r| (stored(&r.editor.model.latex(), upright), r.mode, r.display))
                .collect(),
        };
        let sources: Vec<SourceRow> = rows
            .iter()
            .map(|(latex, mode, display)| SourceRow {
                latex,
                mode: *mode,
                display: *display,
            })
            .collect();
        let text = indent(&format_rows(&sources, &self.profile));
        if self.exam_zh {
            stored_to_exam_zh(&text)
        } else {
            text
        }
    }

    /// The source's text applied to the rows.
    pub fn apply_source(&mut self, text: &str) -> SourceDraft {
        let draft = parse(text, &self.profile);
        let Some(error) = draft.error else {
            self.end_preview();
            let before = self.state();
            let rows: Vec<ParsedRow> = draft
                .rows
                .iter()
                .map(|r| ParsedRow {
                    latex: self.stored_of(&r.latex),
                    ..r.clone()
                })
                .collect();
            if self.set_rows(&rows).is_err() {
                return SourceDraft::Unclosed("unknown-command");
            }
            let after = self.state();
            let now = self.now();
            self.history.record_source(before, after, now);
            return SourceDraft::Applied;
        };
        let kept = self.preview.take().unwrap_or_else(|| self.state());
        let rows: Vec<ParsedRow> = if draft.rows.is_empty() {
            // a wrapper left open: its lines' previews, each in the mode and style of the row at its place
            let Some(values) = draft.preview else {
                self.restore(&kept);
                return SourceDraft::Unclosed(error);
            };
            values
                .iter()
                .enumerate()
                .map(|(i, latex)| {
                    let like = kept.rows.get(i);
                    ParsedRow {
                        latex: self.stored_of(latex),
                        mode: like.map_or(RowMode::Display, |r| r.mode),
                        display: like.map_or_else(Default::default, |r| r.display),
                    }
                })
                .collect()
        } else {
            // each row complete, else its preview, else as it is written; one the rows cannot hold keeps the row's
            // own formula at its place (or stays empty)
            draft
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let shown = [
                        draft::validate(&r.latex).is_none().then(|| r.latex.clone()),
                        draft::preview(&r.latex),
                        Some(r.latex.clone()),
                    ]
                    .into_iter()
                    .flatten()
                    .map(|l| self.stored_of(&l))
                    .find(|l| self.new_editor(l).is_ok())
                    .unwrap_or_else(|| {
                        kept.rows
                            .get(i)
                            .map(|k| k.latex.clone())
                            .unwrap_or_default()
                    });
                    ParsedRow {
                        latex: shown,
                        ..r.clone()
                    }
                })
                .collect()
        };
        match self.set_rows(&rows) {
            Ok(()) => {
                self.preview = Some(kept);
                SourceDraft::Preview(error)
            }
            Err(_) => {
                self.restore(&kept);
                SourceDraft::Unclosed(error)
            }
        }
    }

    /// A formula of the source as the rows store it (the user's spelling read back).
    fn stored_of(&self, user: &str) -> String {
        let latex = if self.exam_zh {
            exam_zh_to_stored(user)
        } else {
            user.to_string()
        };
        stored(&latex, self.settings.judgment.upright)
    }

    /// Whether the rows show a draft's preview.
    pub fn previewing(&self) -> bool {
        self.preview.is_some()
    }

    /// The preview ends: the rows are their own again.
    pub fn end_preview(&mut self) {
        if let Some(kept) = self.preview.take() {
            self.restore(&kept);
        }
    }

    /// The rows made these (stored LaTeX), each in the row at its place (its id kept), the caret at the end of the last.
    fn set_rows(&mut self, parsed: &[ParsedRow]) -> Result<(), String> {
        let mut rows = Vec::with_capacity(parsed.len());
        for (i, p) in parsed.iter().enumerate() {
            let editor = match self.rows.get(i) {
                Some(r) if r.editor.model.latex() == p.latex => None,
                _ => Some(self.new_editor(&p.latex)?),
            };
            rows.push((editor, p.mode, p.display));
        }
        let mut old = std::mem::take(&mut self.rows).into_iter();
        for (editor, mode, display) in rows {
            let row = match (old.next(), editor) {
                (Some(r), None) => Row { mode, display, ..r },
                (Some(r), Some(editor)) => Row {
                    id: r.id,
                    editor,
                    mode,
                    display,
                },
                (None, editor) => Row {
                    id: self.new_id(),
                    editor: editor.expect("a new row has an editor"),
                    mode,
                    display,
                },
            };
            self.rows.push(row);
        }
        self.active = self.rows.len() - 1;
        self.across = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typeset::render::EngineSvgOptions;

    fn rows(latex: &str) -> Rows {
        Rows::new(latex, EngineSvgOptions::default()).expect("rows")
    }

    #[test]
    fn the_source_shows_the_rows_and_a_complete_draft_replaces_them() {
        let mut r = rows("x^2");
        assert_eq!(r.source(), "$$\n  x^2\n$$");
        let id = r.rows[0].id;
        assert_eq!(
            r.apply_source("$$\ny^2\n$$\n\n$$\nz\n$$"),
            SourceDraft::Applied
        );
        assert_eq!(r.rows.len(), 2);
        assert_eq!(r.rows[0].id, id);
        assert_eq!(r.rows[1].editor.model.latex(), "z");
        assert!(r.undo());
        assert_eq!(r.rows.len(), 1);
        assert_eq!(r.rows[0].editor.model.latex(), "x^2");
    }

    #[test]
    fn an_incomplete_draft_previews_and_the_rows_come_back() {
        let mut r = rows("x");
        assert_eq!(
            r.apply_source("$$\n\\frac{a\n$$"),
            SourceDraft::Preview("unbalanced-group")
        );
        assert!(r.previewing());
        assert_eq!(r.rows[0].editor.model.latex(), "\\frac{a}{\\placeholder{}}");
        assert_eq!(
            r.apply_source("$$\n\\foo{"),
            SourceDraft::Unclosed("incomplete-format-wrapper")
        );
        assert!(!r.previewing());
        assert_eq!(r.rows[0].editor.model.latex(), "x");
        r.apply_source("$$\n\\frac{a\n$$");
        assert_eq!(r.source(), "$$\n  x\n$$");
        r.end_preview();
        assert_eq!(r.rows[0].editor.model.latex(), "x");
        assert!(!r.can_undo());
    }

    #[test]
    fn the_user_spelling_is_read_back() {
        let mut r = rows("");
        r.apply_source("$$\nA \\cong B\n$$");
        assert_eq!(r.rows[0].editor.model.latex(), "A \\backcong B");
        assert!(r.source().contains("\\cong"));
    }
}
