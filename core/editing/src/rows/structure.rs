//! Rows split, joined, added and removed, and Up/Down into the next row (rowStructure.ts). A new row takes the mode
//! and display style of the row it comes from. Each change is one step of the history.

use super::Rows;
use crate::navigation::Direction;

/// Whether LaTeX is one complete environment and nothing else (isSingleCompleteLatexEnvironment; comments ignored).
pub(crate) fn single_environment(source: &str) -> bool {
    let masked: String = source
        .lines()
        .map(|line| {
            // a % not escaped starts a comment
            let bytes = line.as_bytes();
            let cut = (0..bytes.len()).find(|&i| bytes[i] == b'%' && !escaped(line, i));
            &line[..cut.unwrap_or(line.len())]
        })
        .collect::<Vec<_>>()
        .join("\n");
    let candidate = masked.trim();
    if !candidate.starts_with("\\begin") {
        return false;
    }
    let mut stack: Vec<&str> = Vec::new();
    let mut i = 0;
    while let Some(found) = candidate[i..].find('\\') {
        let at = i + found;
        i = at + 1;
        let rest = &candidate[at + 1..];
        let kind = if rest.starts_with("begin") {
            "begin"
        } else if rest.starts_with("end") {
            "end"
        } else {
            continue;
        };
        if escaped(candidate, at) {
            continue;
        }
        let after = rest[kind.len()..].trim_start();
        if !after.starts_with('{') {
            continue;
        }
        let Some(close) = after.find('}') else {
            return false;
        };
        let name = after[1..close].trim();
        if name.is_empty() || name.contains('{') {
            return false;
        }
        if stack.is_empty() && at != 0 {
            return false;
        }
        let end = candidate.len() - after.len() + close + 1;
        if kind == "begin" {
            stack.push(name);
        } else {
            if stack.last() != Some(&name) {
                return false;
            }
            stack.pop();
            if stack.is_empty() {
                return candidate[end..].trim().is_empty();
            }
        }
        i = end;
    }
    false
}

/// Whether the character at `index` follows an odd number of backslashes.
pub(crate) fn escaped(s: &str, index: usize) -> bool {
    s.as_bytes()[..index]
        .iter()
        .rev()
        .take_while(|&&b| b == b'\\')
        .count()
        % 2
        == 1
}

/// Two pieces of a row's LaTeX side by side: a command's name never runs into a letter after it (joinLatex).
pub(crate) fn join_latex(left: &str, right: &str) -> String {
    let command_end = left
        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
        .ends_with('\\')
        && left.ends_with(|c: char| c.is_ascii_alphabetic());
    if command_end && right.starts_with(|c: char| c.is_ascii_alphabetic()) {
        format!("{left} {right}")
    } else {
        format!("{left}{right}")
    }
}

/// LaTeX as the formula reads and writes it, spaces and single-character braces aside: two pieces that compare equal
/// joined make the formula they came from.
fn comparable(latex: &str) -> Option<String> {
    let model = crate::model::Model::from_latex(latex, Default::default()).ok()?;
    let written = model.latex();
    let squeezed: String = written.chars().filter(|c| !c.is_whitespace()).collect();
    let chars: Vec<char> = squeezed.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{'
            && i + 2 < chars.len()
            && chars[i + 1].is_ascii_alphanumeric()
            && chars[i + 2] == '}'
        {
            out.push(chars[i + 1]);
            i += 3;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    Some(out)
}

impl Rows {
    /// An empty row after the row at `index`, the caret in it.
    pub(crate) fn add_row_after(&mut self, index: usize) {
        self.history.commit();
        let before = self.state();
        let row = self.row_like(index, "").expect("an empty formula");
        self.rows.insert(index + 1, row);
        self.active = index + 1;
        self.caret_at(0);
        self.push(before);
    }

    /// Enter (splitLineAtCaret): the row split at the caret, a selection removed first; the part after the caret
    /// goes into a new row, the caret at its start. At the end of the row, inside a structure or while a command is
    /// typed, a new empty row comes after it instead.
    pub(crate) fn split_row(&mut self) {
        let index = self.active;
        let e = &self.rows[index].editor;
        let m = &e.model;
        let last = m.last_offset();
        let collapsed = m.selection_is_collapsed();
        let (lo, hi) = if collapsed {
            (m.position(), m.position())
        } else {
            m.range()
        };
        let (lo, hi) = (lo.min(last), hi.min(last));
        if e.latex_group().is_some() || (collapsed && hi >= last) {
            self.add_row_after(index);
            return;
        }
        let original = m.latex();
        let left = m.latex_of(0, lo, true);
        let right = m.latex_of(hi, last, true);
        // offsets inside a structure (a fraction, a matrix) do not split it into two formulas
        if collapsed
            && (right.trim().is_empty()
                || comparable(&format!("{left} {right}")) != comparable(&original))
        {
            self.add_row_after(index);
            return;
        }
        self.history.commit();
        let before = self.state();
        let row = self
            .row_like(index, &right)
            .expect("a part of the formula parses");
        self.rows[index]
            .editor
            .replace_value(&left)
            .expect("a part of the formula parses");
        self.rows.insert(index + 1, row);
        self.active = index + 1;
        self.caret_at(0);
        self.push(before);
    }

    /// Backspace at the start of a row (mergeLineWithPrevious): the row joins the end of the row before it, the
    /// caret where they meet.
    pub(crate) fn join_previous(&mut self) {
        let index = self.active;
        if index == 0 {
            return;
        }
        self.history.commit();
        let before = self.state();
        let previous = self.rows[index - 1].editor.model.latex();
        let current = self.rows[index].editor.model.latex();
        let join = self.rows[index - 1].editor.model.last_offset();
        let joined = join_latex(&previous, &current);
        if self.rows[index - 1].editor.replace_value(&joined).is_err() {
            return;
        }
        self.rows.remove(index);
        self.active = index - 1;
        self.caret_at(join);
        self.push(before);
    }

    /// Backspace in an empty row (removeEmptyLine): the row goes, the caret to the end of the row before it (the
    /// first row: of the row after it). The only row stays.
    pub(crate) fn remove_empty_row(&mut self) {
        if self.rows.len() <= 1 {
            return;
        }
        self.history.commit();
        let before = self.state();
        let index = self.active;
        self.rows.remove(index);
        self.active = index.saturating_sub(1);
        let end = self.rows[self.active].editor.model.last_offset();
        self.caret_at(end);
        self.push(before);
    }

    /// Up or Down with nothing above or below in the formula (moveToAdjacentLine): the caret into the next row at
    /// the same offset (at most its end).
    pub(crate) fn move_vertical(&mut self, direction: Direction) {
        let target = match direction {
            Direction::Back => self.active.checked_sub(1),
            Direction::Forward => Some(self.active + 1).filter(|&i| i < self.rows.len()),
        };
        let Some(target) = target else { return };
        let position = self.rows[self.active].editor.model.position();
        self.activate(target);
        self.caret_at(position);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_environment_and_nothing_else() {
        assert!(single_environment("\\begin{aligned}a\\\\b\\end{aligned}"));
        assert!(single_environment(
            "\\begin{cases}\\begin{matrix}a\\end{matrix}\\end{cases} % note"
        ));
        assert!(!single_environment("\\begin{aligned}a\\end{aligned}x"));
        assert!(!single_environment("x\\begin{aligned}a\\end{aligned}"));
        assert!(!single_environment("a\nb"));
    }

    #[test]
    fn a_command_never_runs_into_a_letter() {
        assert_eq!(join_latex("\\alpha", "b"), "\\alpha b");
        assert_eq!(join_latex("\\alpha", "1"), "\\alpha1");
        assert_eq!(join_latex("a", "b"), "ab");
        assert_eq!(join_latex("\\\\", "b"), "\\\\b");
    }
}
