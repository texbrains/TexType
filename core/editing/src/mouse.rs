//! The mouse (ui/kernel/src/kernel/editor-mathfield/pointer-input.ts).

use crate::editor::*;
use crate::navigation::go_to_stop;

/// The mouse (pointer-input.ts): a click places the caret (Shift: the selection grows to it), a double click selects
/// the item, a triple click the slot, a drag the range from the press.
impl Editor {
    /// A press at a point of the field (`count`: 1, 2 or 3 clicks).
    pub fn press(
        &mut self,
        frame: &crate::pointer::Frame,
        x: f64,
        y: f64,
        count: u32,
        shift: bool,
    ) {
        self.shortcut_buffer.clear();
        let Some(stop) = crate::pointer::hit_test(&self.model, frame, x, y) else {
            return;
        };
        // a click elsewhere resets the field's own style (its alphabet stays)
        if stop != self.model.anchor() {
            let variant = self.default_style.get("variantStyle").cloned();
            self.default_style = typeset::parse::types::Style::new();
            if let Some(v) = variant {
                self.default_style.set("variantStyle", v);
            }
            self.style_bias = crate::styling::StyleBias::Left;
        }
        match count {
            1 if shift => {
                crate::selection::extend_to(&mut self.model, stop);
            }
            1 => {
                go_to_stop(&mut self.model, stop);
                self.pressed = Some(stop);
            }
            2 => {
                if let Some(item) = crate::pointer::item_at(&self.model, frame.to_formula(x, y)) {
                    crate::selection::select_item(&mut self.model, item);
                }
            }
            _ => {
                crate::selection::select_slot(&mut self.model, stop);
            }
        }
        self.after_pointer();
    }

    /// The mouse moved with the button held: the selection runs from the press to the stop there.
    pub fn drag(&mut self, frame: &crate::pointer::Frame, x: f64, y: f64) {
        let Some(anchor) = self.pressed else { return };
        if let Some(stop) = crate::pointer::hit_test(&self.model, frame, x, y) {
            crate::selection::select(&mut self.model, anchor, stop);
            self.after_pointer();
        }
    }

    /// The button was let go.
    pub fn release(&mut self) {
        self.pressed = None;
    }

    fn after_pointer(&mut self) {
        if !self.model.selection_is_collapsed() {
            self.shortcut_buffer.clear();
        }
        // leaving a word (or a command being typed) may change the formula: one step of the history
        let before = self.snapshot();
        self.selection_changed();
        if self.model.selection_is_collapsed() {
            self.judge_input(false);
        }
        self.record(before, crate::history::EditKind::Replace);
        self.relayout();
    }
}
