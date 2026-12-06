//! The mouse on the rows (useRowsPointer.ts, AxMath; ui/kernel/EDITING.md §6.9): a press in a row is its formula's
//! (the caret placed, a double or triple click selecting); a drag selects within the row until the pointer reaches
//! another row, then the rows select from the press, each end at the top level of its formula. Shift+press selects
//! from the caret (or the selection's anchor) to the point, across rows too. A press on a selection drags it (`drag`).
//! Points are px of the rows' area.

use super::{Point, Press, Rows};

impl Rows {
    /// The row and stop a point means (in `row` if given).
    pub(crate) fn point_at(
        &self,
        frames: &[super::RowFrame],
        x: f64,
        y: f64,
        row: Option<usize>,
    ) -> Option<Point> {
        let row = row.or_else(|| Rows::row_at(frames, y))?;
        let frame = self.pointer_frame(frames, row);
        let x = formula_x(frames, row, x);
        let offset = crate::pointer::hit_test(&self.rows[row].editor.model, &frame, x, y)?;
        Some(Point { row, offset })
    }

    /// A press (`count`: 1, 2 or 3 clicks); below the last row nothing happens.
    pub fn press(&mut self, x: f64, y: f64, count: u32, shift: bool) {
        if count == 1 && self.press_on_selection(x, y) {
            return;
        }
        let frames = self.frames();
        let Some(row) = Rows::row_at(&frames, y) else {
            return;
        };
        let frame = self.pointer_frame(&frames, row);
        let fx = formula_x(&frames, row, x);
        if shift {
            let Some(focus) = self.point_at(&frames, x, y, Some(row)) else {
                return;
            };
            let anchor = self.across.map(|a| a.anchor).unwrap_or(Point {
                row: self.active,
                offset: self.active_editor().model.anchor(),
            });
            // in the caret's row the formula extends its own selection
            if self.across.is_none() && anchor.row == focus.row {
                self.in_active(true, |e| e.press(&frame, fx, y, count, true));
                return;
            }
            self.select_rows(anchor, focus);
            self.press = Some(Press {
                anchor,
                across: true,
                last: Some(focus),
            });
            return;
        }
        self.clear_across();
        self.activate(row);
        let anchor = self.point_at(&frames, x, y, Some(row));
        self.in_active(true, |e| e.press(&frame, fx, y, count, false));
        self.press = anchor.map(|anchor| Press {
            anchor,
            across: false,
            last: None,
        });
    }

    /// The pointer moved with the button held.
    pub fn drag(&mut self, x: f64, y: f64) {
        if self.drag_to(x, y) {
            return;
        }
        let Some(mut press) = self.press else { return };
        let frames = self.frames();
        // below every row nothing changes
        let Some(focus) = self.point_at(&frames, x, y, None) else {
            return;
        };
        if !press.across {
            if focus.row == press.anchor.row {
                let frame = self.pointer_frame(&frames, focus.row);
                let fx = formula_x(&frames, focus.row, x);
                self.in_active(true, |e| e.drag(&frame, fx, y));
                return;
            }
            // one owner of the gesture from now on: the rows
            press.across = true;
            self.rows[self.active].editor.release();
        }
        // AxMath selects again only when an end changes
        if press.last != Some(focus) {
            press.last = Some(focus);
            self.select_rows(press.anchor, focus);
        }
        self.press = Some(press);
    }

    /// The button was let go (`copy`: Ctrl held): a dragged selection is dropped; a selection across rows stays, its
    /// focus's row the active one.
    pub fn release(&mut self, x: f64, y: f64, copy: bool) {
        if self.drop_at(x, y, copy) {
            return;
        }
        self.press = None;
        self.rows[self.active].editor.release();
    }
}

/// A point's x as the row's formula was laid out (the room alignment markers add taken out).
pub(crate) fn formula_x(frames: &[super::RowFrame], row: usize, x: f64) -> f64 {
    let f = &frames[row];
    f.x + f.unshifted(x - f.x)
}
