//! Smart fences (insertSmartFence in ui/kernel/src/kernel/editor-mathfield/keyboard-input.ts): an opening bracket
//! typed makes a pair `\left( \right?` with the caret in it; a closing bracket closes the pair it belongs to, or makes a
//! pair of an opening bracket typed before it; over a selection a bracket wraps it. `|` is not a fence key.

use crate::editor::{After, Editor, Insertion, Styled};
use crate::structures::{is_last_sibling, left_sibling, right_sibling, siblings};
use typeset::parse::atoms::structures::new_leftright;
use typeset::parse::delimiters::{left_delim_of, right_delim_of};
use typeset::parse::{AtomId, AtomKind, AtomType, BranchName, Tree};

const OPENS: [&str; 7] = ["(", "\\lparen", "{", "\\{", "\\lbrace", "[", "\\lbrack"];
const CLOSES: [&str; 7] = [")", "\\rparen", "}", "\\}", "\\rbrace", "]", "\\rbrack"];

fn delims(tree: &Tree, atom: AtomId) -> Option<(Option<String>, Option<String>)> {
    match &tree.atom(atom).kind {
        AtomKind::LeftRight {
            left_delim,
            right_delim,
            ..
        } => Some((left_delim.clone(), right_delim.clone())),
        _ => None,
    }
}

fn is_leftright(tree: &Tree, atom: AtomId) -> bool {
    delims(tree, atom).is_some()
}

fn set_left(tree: &mut Tree, atom: AtomId, value: &str) {
    if let AtomKind::LeftRight { left_delim, .. } = &mut tree.atom_mut(atom).kind {
        *left_delim = Some(value.to_string());
    }
    tree.set_dirty(atom);
}

fn set_right(tree: &mut Tree, atom: AtomId, value: &str) {
    if let AtomKind::LeftRight { right_delim, .. } = &mut tree.atom_mut(atom).kind {
        *right_delim = Some(value.to_string());
    }
    tree.set_dirty(atom);
}

fn open_or_unset(d: &Option<String>) -> bool {
    matches!(d.as_deref(), Some("?") | Some("."))
}

fn is_valid_close(open: Option<&str>, close: &str) -> bool {
    let Some(open) = open else { return true };
    if OPENS.contains(&open) {
        return CLOSES.contains(&close);
    }
    right_delim_of(open) == Some(close)
}

fn is_valid_open(open: &str, close: Option<&str>) -> bool {
    let Some(close) = close else { return true };
    if CLOSES.contains(&close) {
        return OPENS.contains(&open);
    }
    left_delim_of(close) == Some(open)
}

fn first_child(tree: &Tree, atom: AtomId) -> AtomId {
    tree.branch(atom, BranchName::Body)
        .and_then(|b| b.first().copied())
        .expect("a fence has a body")
}

fn last_child(tree: &Tree, atom: AtomId) -> AtomId {
    tree.branch(atom, BranchName::Body)
        .and_then(|b| b.last().copied())
        .expect("a fence has a body")
}

fn is_digit_atom(tree: &Tree, atom: AtomId) -> bool {
    tree.is(atom, AtomType::Mord)
        && tree
            .atom(atom)
            .value
            .as_deref()
            .is_some_and(|v| v.len() == 1 && v.as_bytes()[0].is_ascii_digit())
}

impl Editor {
    /// A fence key typed in math; false when it is no fence here (it is then typed as a character).
    pub(crate) fn smart_fence(&mut self, key: char) -> bool {
        let fence = match key {
            '(' => "(",
            ')' => ")",
            '{' => "\\lbrace",
            '}' => "\\rbrace",
            '[' => "\\lbrack",
            ']' => "\\rbrack",
            _ => return false,
        };
        self.fence(fence)
    }

    fn fence(&mut self, fence: &str) -> bool {
        let m = &mut self.model;
        let atom = m.at(m.position()).expect("the caret is at an atom");
        let parent = m.tree.atom(atom).parent;
        // in TypeScript LEFT_DELIM[fence] (the opening one of a closing fence) and RIGHT_DELIM[fence]
        let l_delim = if CLOSES.contains(&fence) || matches!(fence, "|") {
            left_delim_of(fence)
        } else {
            None
        };
        let r_delim = if l_delim.is_none() {
            right_delim_of(fence)
        } else {
            None
        };
        if !m.selection_is_collapsed() {
            let (start, end) = m.range();
            let anchor = m.at(start).expect("an atom");
            let body: Vec<AtomId> = m
                .extract_atoms(start, end)
                .into_iter()
                .filter(|&a| !m.tree.is(a, AtomType::First))
                .collect();
            let pair = new_leftright(
                &mut m.tree,
                "left...right",
                &body,
                fence,
                r_delim.unwrap_or(""),
                None,
            );
            let owner = parent.expect("an atom in a slot");
            m.tree.add_children_after(owner, &[pair], anchor);
            m.refresh_offsets();
            let (f, l) = (first_child(&m.tree, pair), last_child(&m.tree, pair));
            let (f, l) = (
                m.offset_of(f).expect("an atom"),
                m.offset_of(l).expect("an atom"),
            );
            m.set_selection(f, l);
            self.relayout();
            return true;
        }
        if let Some(r_delim) = r_delim {
            // at the start of a pair whose opening side is still open: it is this fence
            if let Some(p) = parent.filter(|&p| is_leftright(&m.tree, p)) {
                let (left, _) = delims(&m.tree, p).expect("a pair");
                if first_child(&m.tree, p) == atom && open_or_unset(&left) {
                    set_left(&mut m.tree, p, fence);
                    self.relayout();
                    return true;
                }
            }
            // a closing bracket further on in the slot: the pair runs from here to it
            if !parent.is_some_and(|p| is_leftright(&m.tree, p)) {
                let mut sibling = Some(atom);
                while let Some(s) = sibling {
                    if m.tree.is(s, AtomType::Mclose)
                        && m.tree.atom(s).value.as_deref() == Some(r_delim)
                    {
                        break;
                    }
                    sibling = right_sibling(&m.tree, s);
                }
                if let Some(s) = sibling {
                    let (from, to) = (
                        m.offset_of(atom).expect("an atom"),
                        m.offset_of(s).expect("an atom"),
                    );
                    let mut body = m.extract_atoms(from, to);
                    body.pop();
                    body.retain(|&a| !m.tree.is(a, AtomType::First));
                    let pair =
                        new_leftright(&mut m.tree, "left...right", &body, fence, r_delim, None);
                    m.tree
                        .add_children_after(parent.expect("in a slot"), &[pair], atom);
                    m.refresh_offsets();
                    let f = m.offset_of(first_child(&m.tree, pair)).expect("an atom");
                    m.set_selection(f, f);
                    self.relayout();
                    return true;
                }
            }
            // a pair further on in the slot whose opening side is open: it opens here
            let last = m
                .offset_of(*siblings(&m.tree, atom).last().expect("siblings"))
                .expect("an atom");
            let mut i = m.position();
            while i <= last {
                let a = m.at(i).expect("an atom");
                if let Some((left, right)) = delims(&m.tree, a) {
                    if open_or_unset(&left) && is_valid_open(fence, right.as_deref()) {
                        break;
                    }
                }
                i += 1;
            }
            if i <= last {
                let pair = m.at(i).expect("an atom");
                set_left(&mut m.tree, pair, fence);
                let moved: Vec<AtomId> = m
                    .extract_atoms(m.position(), i - 1)
                    .into_iter()
                    .filter(|&a| !m.tree.is(a, AtomType::First))
                    .collect();
                let branch = m.tree.atom(pair).parent_branch.expect("in a slot");
                if let typeset::parse::Branch::Named(b) = branch {
                    m.tree.add_children(pair, &moved, b);
                }
                m.refresh_offsets();
                let p = m.position() + 1;
                m.set_selection(p, p);
                self.relayout();
                return true;
            }
            // inside a pair whose opening side is open: it opens here, what is before the caret goes before it
            if let Some(p) = parent.filter(|&p| is_leftright(&m.tree, p)) {
                let (left, right) = delims(&m.tree, p).expect("a pair");
                if open_or_unset(&left) && is_valid_open(fence, right.as_deref()) {
                    set_left(&mut m.tree, p, fence);
                    let first = m
                        .offset_of(*siblings(&m.tree, atom).first().expect("siblings"))
                        .expect("an atom");
                    let moved = m.extract_atoms(first, m.position());
                    let outer = m.tree.atom(p).parent.expect("a pair in a slot");
                    for a in moved {
                        m.tree.add_child_before(outer, a, p);
                    }
                    self.relayout();
                    return true;
                }
            }
            let in_bars = parent.is_some_and(|p| {
                delims(&m.tree, p).is_some_and(|(l, _)| l.as_deref() == Some("|"))
            });
            if !in_bars {
                // a parenthesis after a decimal number is a character (an interval's bound)
                if fence == "(" {
                    let mut i = m.position() as isize - 1;
                    while i >= 0 {
                        let a = m.at(i as usize).expect("an atom");
                        if m.tree.is(a, AtomType::First) {
                            break;
                        }
                        if is_digit_atom(&m.tree, a) {
                            i -= 1;
                            continue;
                        }
                        let decimal =
                            crate::structures::is_digit(&m.tree, a) && !is_digit_atom(&m.tree, a);
                        if decimal {
                            return false;
                        }
                        break;
                    }
                }
                let style = self.insert_style();
                self.insert(
                    &format!("\\left{fence}\\right?"),
                    Insertion::ReplaceSelection,
                    After::Placeholder,
                    Styled::Typed(style),
                );
                // the new pair closes right where it is typed, empty, the caret in it
                let m = &mut self.model;
                if let Some(pair) =
                    right_sibling(&m.tree, atom).filter(|&p| is_leftright(&m.tree, p))
                {
                    m.tree.set_children(pair, Some(&[]), BranchName::Body);
                    m.refresh_offsets();
                    let f = m.offset_of(first_child(&m.tree, pair)).expect("an atom");
                    m.set_selection(f, f);
                    self.relayout();
                }
                return true;
            }
            return false;
        }
        let Some(l_delim) = l_delim else { return false };
        // a closing parenthesis after (digits is a character (an interval's bound)
        if fence == ")" {
            let mut i = m.position() as isize - 1;
            let mut digits = false;
            while i >= 0 {
                let a = m.at(i as usize).expect("an atom");
                if m.tree.is(a, AtomType::First) {
                    break;
                }
                if is_digit_atom(&m.tree, a) {
                    digits = true;
                    i -= 1;
                    continue;
                }
                break;
            }
            if digits && i >= 0 {
                let a = m.at(i as usize).expect("an atom");
                if m.tree.is(a, AtomType::Mopen) && m.tree.atom(a).value.as_deref() == Some("(") {
                    return false;
                }
            }
        }
        // an opening bracket typed before in the slot: the pair runs from it to here
        let mut sibling = Some(atom);
        while let Some(s) = sibling {
            if m.tree.is(s, AtomType::Mopen) && m.tree.atom(s).value.as_deref() == Some(l_delim) {
                let insert_after = left_sibling(&m.tree, s).expect("an item has a left sibling");
                let (from, to) = (
                    m.offset_of(insert_after).expect("an atom"),
                    m.offset_of(atom).expect("an atom"),
                );
                let mut body = m.extract_atoms(from, to);
                if !body.is_empty() {
                    body.remove(0);
                }
                let pair = new_leftright(&mut m.tree, "left...right", &body, l_delim, fence, None);
                m.tree
                    .add_children_after(parent.expect("in a slot"), &[pair], insert_after);
                m.refresh_offsets();
                let o = m.offset_of(pair).expect("an atom");
                m.set_selection(o, o);
                self.relayout();
                return true;
            }
            sibling = left_sibling(&m.tree, s);
        }
        // at the end of a pair it may close: it closes it
        if let Some(p) = parent.filter(|&p| is_leftright(&m.tree, p)) {
            let (left, _) = delims(&m.tree, p).expect("a pair");
            if is_last_sibling(&m.tree, atom) && is_valid_close(left.as_deref(), fence) {
                set_right(&mut m.tree, p, fence);
                m.refresh_offsets();
                let o = m.position() + 1;
                m.set_selection(o, o);
                self.relayout();
                return true;
            }
        }
        // a pair before in the slot whose closing side is open: it closes here
        let first = m
            .offset_of(*siblings(&m.tree, atom).first().expect("siblings"))
            .expect("an atom") as isize;
        let mut i = m.position() as isize;
        while i >= first {
            let a = m.at(i as usize).expect("an atom");
            if let Some((left, right)) = delims(&m.tree, a) {
                if open_or_unset(&right) && is_valid_close(left.as_deref(), fence) {
                    break;
                }
            }
            i -= 1;
        }
        if i >= first {
            let pair = m.at(i as usize).expect("an atom");
            set_right(&mut m.tree, pair, fence);
            // the caret keeps its offset: on what it followed, now inside the pair
            let caret = m.position();
            let moved = m.extract_atoms(i as usize, caret);
            if let Some(typeset::parse::Branch::Named(b)) = m.tree.atom(pair).parent_branch {
                m.tree.add_children(pair, &moved, b);
            }
            m.refresh_offsets();
            m.set_selection(caret, caret);
            self.relayout();
            return true;
        }
        // inside a pair whose closing side is open: it closes here, what follows the caret goes after it
        if let Some(p) = parent.filter(|&p| is_leftright(&m.tree, p)) {
            let (left, right) = delims(&m.tree, p).expect("a pair");
            if open_or_unset(&right) && is_valid_close(left.as_deref(), fence) {
                set_right(&mut m.tree, p, fence);
                let last = m
                    .offset_of(*siblings(&m.tree, atom).last().expect("siblings"))
                    .expect("an atom");
                let moved = m.extract_atoms(m.position(), last);
                let outer = m.tree.atom(p).parent.expect("a pair in a slot");
                if let Some(typeset::parse::Branch::Named(b)) = m.tree.atom(p).parent_branch {
                    m.tree.add_children(outer, &moved, b);
                }
                m.refresh_offsets();
                let o = m.offset_of(p).expect("an atom");
                m.set_selection(o, o);
                self.relayout();
                return true;
            }
        }
        // at the end of a pair's slot inside an open pair: the fence closes the outer pair
        let grandparent = parent.and_then(|p| m.tree.atom(p).parent);
        if let Some(g) = grandparent.filter(|&g| is_leftright(&m.tree, g)) {
            let (_, right) = delims(&m.tree, g).expect("a pair");
            if open_or_unset(&right)
                && m.at(m.position())
                    .is_some_and(|a| is_last_sibling(&m.tree, a))
            {
                let o = m.offset_of(g).expect("an atom");
                m.set_selection(o, o);
                return self.fence(fence);
            }
        }
        false
    }
}
