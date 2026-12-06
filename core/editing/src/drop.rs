//! A dragged selection let go in a formula (ui/kernel/src/kernel/editor-mathfield/selection-drag.ts,
//! ui/kernel/EDITING.md §6.12): what is dropped goes in at a stop (an empty slot's: in place of its placeholder) and is
//! selected; a moved range is taken out as Backspace takes it (a slot left empty keeps its placeholder). Within one
//! formula the move is one edit.

use crate::editor::{After, Editor, Insertion, Styled};
use crate::history::EditKind;

impl Editor {
    /// Whether a point (px of the rows' area) is on the selection's highlight: its boxes in device pixels, each merged
    /// with the one before when both have the same top and bottom (pointOnSelection).
    pub fn point_on_selection(&self, frame: &crate::pointer::Frame, x: f64, y: f64) -> bool {
        let m = &self.model;
        if m.selection_is_collapsed() || m.selection_is_placeholder() {
            return false;
        }
        let s = frame.scale;
        let device = |v: f64| (v * s).trunc() as i64;
        let mut rects: Vec<[i64; 4]> = Vec::new();
        for b in crate::shapes::selection_boxes(m) {
            let r = [
                device(frame.left + b.x0 * frame.px_per_sp),
                device(frame.baseline_top + b.y0 * frame.px_per_sp),
                device(frame.left + b.x1 * frame.px_per_sp),
                device(frame.baseline_top + b.y1 * frame.px_per_sp),
            ];
            if r[2] <= r[0] || r[3] <= r[1] {
                continue;
            }
            match rects.last_mut() {
                Some(last) if last[1] == r[1] && last[3] == r[3] => {
                    last[0] = last[0].min(r[0]);
                    last[2] = last[2].max(r[2]);
                }
                _ => rects.push(r),
            }
        }
        let (px, py) = (device(x), device(y));
        rects
            .iter()
            .any(|r| px >= r[0] && px < r[2] && py >= r[1] && py < r[3])
    }

    /// LaTeX put in at a stop, selected; the range it takes.
    pub(crate) fn drop_insert(&mut self, stop: usize, latex: &str) -> (usize, usize) {
        crate::navigation::go_to_stop(&mut self.model, stop);
        self.insert(
            latex,
            Insertion::ReplaceSelection,
            After::Item,
            Styled::Preserve,
        );
        self.model.range()
    }

    /// A range taken out as Backspace takes it.
    pub(crate) fn drop_remove(&mut self, start: usize, end: usize) {
        self.model.set_selection(start, end);
        self.delete_backward();
    }

    /// The selection [start, end] moved (or copied) to a stop of the same formula: one edit, the dropped part
    /// selected (dropWithin).
    pub fn drop_within(&mut self, start: usize, end: usize, target: usize, copy: bool) {
        let before = self.snapshot();
        let latex = self.model.latex_of(start, end, true);
        if copy {
            self.drop_insert(target, &latex);
        } else if target > end {
            // put in first (after the selection its offsets stay), then the selection goes: the copy moves left by
            // what that took out
            let (lo, hi) = self.drop_insert(target, &latex);
            let last = self.model.last_offset();
            self.drop_remove(start, end);
            let shift = last - self.model.last_offset();
            self.model.set_selection(lo - shift, hi - shift);
        } else {
            self.drop_remove(start, end);
            self.drop_insert(target, &latex);
        }
        self.relayout();
        self.record(before, EditKind::Replace);
    }
}
