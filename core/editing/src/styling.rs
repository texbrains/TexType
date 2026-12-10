//! The style of what is typed (ui/kernel/src/kernel/editor-mathfield/styling.ts, computeInsertStyle; editor-model/
//! array.ts, the persistent typing style): a typed glyph takes the style of the glyph beside the caret (its colour,
//! its alphabet), or the field's own style after Space or a style button; the typing style (bold, italic, colour
//! chosen for what is typed next) goes on top. The style a typing style added to a glyph is never inherited from it.

use crate::editor::Editor;
use crate::model::Mode;
use crate::structures::{left_sibling, right_sibling};
use typeset::parse::types::{SVal, Style};
use typeset::parse::{AtomId, AtomType, ParseMode};

/// Which neighbour of the caret a typed glyph takes its style from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StyleBias {
    #[default]
    Left,
    Right,
    /// the field's own style (after Space or a style button)
    None,
}

/// The style chosen for what is typed next (bold, italic: None keeps the glyph's own slant; colours).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TypingStyle {
    pub bold: bool,
    pub italic: Option<bool>,
    pub color: Option<String>,
    pub background_color: Option<String>,
}

/// Which characters are italic by default (letterShapeStyle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LetterShape {
    Iso,
    #[default]
    Tex,
    French,
    Upright,
}

const PERSISTENT_KEYS: [&str; 8] = [
    "variant",
    "variantStyle",
    "fontSeries",
    "fontShape",
    "color",
    "backgroundColor",
    "verbatimColor",
    "verbatimBackgroundColor",
];

type Snapshot = Vec<Option<SVal>>;

/// What a typing style changed on a glyph: its persistent keys before and after, and which changed.
pub(crate) struct Applied {
    before: Snapshot,
    after: Snapshot,
    keys: Vec<usize>,
}

fn snapshot(style: &Style) -> Snapshot {
    PERSISTENT_KEYS
        .iter()
        .map(|k| style.get(k).cloned())
        .collect()
}

// The letter shape ranges (modes-math.ts), as today's patterns read.
fn shape_range(value: &str) -> Option<usize> {
    let mut chars = value.chars();
    let first = chars.next()?;
    let single = chars.next().is_none();
    if single && first.is_ascii_lowercase() {
        return Some(0);
    }
    if single && first.is_ascii_uppercase() {
        return Some(1);
    }
    let lower = ('\u{3B1}'..='\u{3C9}').contains(&first)
        || value.contains(['\u{3D1}', '\u{3D5}', '\u{3D6}', '\u{3F1}'])
        || value.ends_with("\u{3F5}]");
    if lower {
        return Some(2);
    }
    let upper = single
        && matches!(
            first,
            '\u{393}'
                | '|'
                | '\u{394}'
                | '\u{398}'
                | '\u{39B}'
                | '\u{39E}'
                | '\u{3A0}'
                | '\u{3A3}'
                | '\u{3A5}'
                | '\u{3A6}'
                | '\u{3A8}'
                | '\u{3A9}'
        );
    upper.then_some(3)
}

fn default_italic(shape: LetterShape, value: &str) -> bool {
    let modifiers = match shape {
        LetterShape::Iso => [true, true, true, true],
        LetterShape::Tex => [true, true, true, false],
        LetterShape::French => [true, false, false, false],
        LetterShape::Upright => [false, false, false, false],
    };
    shape_range(value).is_some_and(|i| modifiers[i])
}

impl Editor {
    /// The offset of the glyph a neighbour stands for (ungroup): a group gives its first or last atom.
    fn ungroup(&self, atom: Option<AtomId>) -> Option<usize> {
        let m = &self.model;
        let atom = atom?;
        if m.tree.is(atom, AtomType::First) && self.style_bias != StyleBias::Right {
            return None;
        }
        if !m.tree.is(atom, AtomType::Group) {
            return m.offset_of(atom);
        }
        let body = m.tree.branch(atom, typeset::parse::BranchName::Body)?;
        if body.len() < 2 {
            return None;
        }
        let pick = if self.style_bias != StyleBias::Right {
            body[0]
        } else {
            *body.last().expect("atoms")
        };
        m.offset_of(pick)
    }

    /// The glyph a typed one takes its style from, if any.
    fn style_source(&self) -> Option<AtomId> {
        if self.style_bias == StyleBias::None {
            return None;
        }
        let atom = self.model.at(self.model.position())?;
        let offset = if self.style_bias == StyleBias::Right {
            self.ungroup(right_sibling(&self.model.tree, atom))
        } else {
            self.ungroup(Some(atom))
        };
        self.model.at(offset?)
    }

    /// The style of a glyph typed at the caret (computeInsertStyle).
    pub(crate) fn insert_style(&self) -> Style {
        match self.model.mode() {
            Mode::Latex => Style::new(),
            _ if self.style_bias == StyleBias::None => self.default_style.clone(),
            Mode::Text => self.style_source().map_or_else(
                || self.default_style.clone(),
                |a| self.model.tree.atom(a).style.clone(),
            ),
            Mode::Math => match self.style_source() {
                None => self.default_style.clone(),
                Some(a) => {
                    let mut style = self.model.tree.atom(a).style.clone();
                    style.set_str("variant", "normal");
                    style.merged(&self.default_style)
                }
            },
        }
    }

    /// The style of a typed character: a character that is no letter or digit keeps no alphabet.
    pub(crate) fn char_style(&self, c: &str) -> Style {
        let mut style = self.insert_style();
        let alphanumeric = c.chars().count() == 1 && c.chars().all(|c| c.is_ascii_alphanumeric());
        if !alphanumeric && self.style_bias != StyleBias::None {
            style.set_str("variant", "normal");
            style.set("variantStyle", SVal::Undefined);
        }
        style
    }

    /// The glyphs of new atoms a typing style applies to (kernelPersistentTypingGlyphs).
    fn typing_glyphs(&self, atoms: &[AtomId]) -> Vec<AtomId> {
        let tree = &self.model.tree;
        let mut result = Vec::new();
        let mut stack: Vec<AtomId> = atoms.iter().rev().copied().collect();
        while let Some(a) = stack.pop() {
            let children = crate::structures::children(tree, a, self.model.fraction_order);
            let at = tree.atom(a);
            if children.is_empty()
                && at.mode != ParseMode::Latex
                && !matches!(
                    at.type_,
                    Some(AtomType::First | AtomType::Placeholder | AtomType::Prompt)
                )
                && at.value.as_deref().is_some_and(|v| !v.is_empty())
            {
                result.push(a);
            }
            stack.extend(children.into_iter().rev());
        }
        result
    }

    /// The bold and italic a glyph is set in (kernelAtomFont).
    fn atom_font(&self, atom: AtomId) -> (bool, bool) {
        let a = self.model.tree.atom(atom);
        let s = &a.style;
        if a.mode == ParseMode::Text {
            let bold = matches!(s.str("fontSeries"), Some("b" | "bx"));
            let italic = matches!(s.str("fontShape"), Some("it" | "sl"));
            return (bold, italic);
        }
        let variant = s.str("variant").unwrap_or("normal");
        let variant_style = s.str("variantStyle").unwrap_or("");
        let symbol_bold = !s.has("variant") && variant_style == "bold";
        let italic = variant_style.contains("italic")
            || ((variant_style.is_empty() || symbol_bold)
                && variant == "normal"
                && default_italic(self.letter_shape, a.value.as_deref().unwrap_or("")));
        (variant_style.contains("bold"), italic)
    }

    /// A math glyph's style for a font (kernelMathFontStyle): bold in the glyph's own slant is symbol-wide bold
    /// (\bm); another slant is the alphabet (\mathbf, \mathbfit).
    fn math_font_style(&self, atom: AtomId, style: &mut Style, bold: bool, italic: bool) {
        let variant = style.str("variant").unwrap_or("normal").to_string();
        let set_variant_style = |style: &mut Style, v: Option<&str>| match v {
            Some(v) => style.set_str("variantStyle", v),
            None => style.set("variantStyle", SVal::Undefined),
        };
        if !["normal", "main", "ams"].contains(&variant.as_str()) {
            let v = match (bold, italic) {
                (true, true) => Some("bolditalic"),
                (true, false) => Some("bold"),
                (false, true) => Some("italic"),
                (false, false) => None,
            };
            set_variant_style(style, v);
            return;
        }
        let own_slant = italic
            == default_italic(
                self.letter_shape,
                self.model.tree.atom(atom).value.as_deref().unwrap_or(""),
            );
        if bold && own_slant {
            style.set("variant", SVal::Undefined);
            style.set_str("variantStyle", "bold");
            return;
        }
        style.set_str("variant", if italic { "main" } else { "normal" });
        set_variant_style(
            style,
            Some(match (bold, italic) {
                (true, true) => "bolditalic",
                (true, false) => "bold",
                (false, true) => "italic",
                (false, false) => "up",
            }),
        );
        if !bold && own_slant {
            style.set_str("variant", "normal");
            style.set("variantStyle", SVal::Undefined);
        }
    }

    /// The typing style on new glyphs (kernelApplyPersistentTypingStyle): first the style a typing style added to the
    /// glyph they inherited from is taken off them, then the current typing style goes on.
    pub(crate) fn apply_typing_style(&mut self, atoms: &[AtomId]) {
        let glyphs = self.typing_glyphs(atoms);
        if let Some(mark) = self.style_source().and_then(|s| self.applied.get(&s)) {
            let (before, after, keys) =
                (mark.before.clone(), mark.after.clone(), mark.keys.clone());
            for &g in &glyphs {
                let mut style = self.model.tree.atom(g).style.clone();
                let mut changed = false;
                for &k in &keys {
                    let key = PERSISTENT_KEYS[k];
                    if style.get(key) != after[k].as_ref() {
                        continue;
                    }
                    match &before[k] {
                        None => style.remove(key),
                        Some(v) => style.set(key, v.clone()),
                    }
                    changed = true;
                }
                if changed {
                    self.model.tree.atom_mut(g).style = style;
                    self.model.tree.set_dirty(g);
                }
            }
        }
        let Some(typing) = self.typing_style.clone() else {
            return;
        };
        if !typing.bold
            && typing.italic.is_none()
            && typing.color.is_none()
            && typing.background_color.is_none()
        {
            return;
        }
        for g in glyphs {
            let before = snapshot(&self.model.tree.atom(g).style);
            let mut style = self.model.tree.atom(g).style.clone();
            if typing.bold || typing.italic.is_some() {
                let (mut bold, mut italic) = self.atom_font(g);
                if typing.bold {
                    bold = true;
                }
                if let Some(i) = typing.italic {
                    italic = i;
                }
                match self.model.tree.atom(g).mode {
                    ParseMode::Text => {
                        if typing.bold {
                            style.set_str("fontSeries", if bold { "b" } else { "m" });
                        }
                        if typing.italic.is_some() {
                            style.set_str("fontShape", if italic { "it" } else { "n" });
                        }
                    }
                    ParseMode::Math => self.math_font_style(g, &mut style, bold, italic),
                    ParseMode::Latex => {}
                }
            }
            if let Some(c) = &typing.color {
                style.set_str("color", c);
            }
            if let Some(c) = &typing.background_color {
                style.set_str("backgroundColor", c);
            }
            let after = snapshot(&style);
            self.model.tree.atom_mut(g).style = style;
            self.model.tree.set_dirty(g);
            let keys: Vec<usize> = (0..PERSISTENT_KEYS.len())
                .filter(|&k| before[k] != after[k])
                .collect();
            if keys.is_empty() {
                self.applied.remove(&g);
            } else {
                self.applied.insert(
                    g,
                    Applied {
                        before,
                        after,
                        keys,
                    },
                );
            }
        }
    }

    /// The style for what is typed next (the typing format buttons); None turns it off.
    pub fn set_typing_style(&mut self, style: Option<TypingStyle>) {
        self.typing_style = style;
    }
}

/// A style button on the selection: bold or italic toggled, or a text or background colour set (None removes it).
#[derive(Debug, Clone, PartialEq)]
pub enum SelectionStyle {
    Bold,
    Italic,
    Color(Option<String>),
    Background(Option<String>),
}

impl Editor {
    /// The atoms of the selection with all their descendants (getAtoms with includeChildren).
    fn selected_atoms(&self) -> Vec<AtomId> {
        let (lo, hi) = self.model.range();
        let mut out: Vec<AtomId> = Vec::new();
        let mut stack: Vec<AtomId> = self.model.atoms_in(lo, hi).into_iter().rev().collect();
        while let Some(a) = stack.pop() {
            if out.contains(&a) {
                continue;
            }
            out.push(a);
            stack.extend(
                crate::structures::children(&self.model.tree, a, self.model.fraction_order)
                    .into_iter()
                    .rev(),
            );
        }
        out
    }

    /// The glyphs among atoms: what carries a font (containers do not).
    fn glyphs(&self, atoms: &[AtomId]) -> Vec<AtomId> {
        atoms
            .iter()
            .copied()
            .filter(|&a| {
                let at = self.model.tree.atom(a);
                !matches!(
                    at.type_,
                    Some(AtomType::First | AtomType::Placeholder | AtomType::Prompt)
                ) && at.value.as_deref().is_some_and(|v| !v.is_empty())
            })
            .collect()
    }

    /// Whether every glyph of the selection is bold, and italic (kernelSelectionFont); None when it holds no glyph.
    pub fn selection_font(&self) -> Option<(bool, bool)> {
        if self.model.selection_is_collapsed() {
            return None;
        }
        let glyphs = self.glyphs(&self.selected_atoms());
        if glyphs.is_empty() {
            return None;
        }
        let fonts: Vec<(bool, bool)> = glyphs.iter().map(|&g| self.atom_font(g)).collect();
        Some((fonts.iter().all(|f| f.0), fonts.iter().all(|f| f.1)))
    }

    /// Bold or italic on the selection's glyphs, off when all have it (kernelToggleSelectionStyle).
    fn toggle_selection_font(&mut self, bold: bool) -> bool {
        if self.model.selection_is_collapsed() {
            return false;
        }
        let atoms = self.selected_atoms();
        let glyphs = self.glyphs(&atoms);
        if glyphs.is_empty() {
            return false;
        }
        self.shortcut_buffer_clear();
        let fonts: Vec<(bool, bool)> = glyphs.iter().map(|&g| self.atom_font(g)).collect();
        let enabled = !fonts.iter().all(|f| if bold { f.0 } else { f.1 });
        // containers lose their alphabet, or their old context would override the glyphs
        for &a in &atoms {
            if glyphs.contains(&a) || self.model.tree.is(a, AtomType::First) {
                continue;
            }
            let style = &mut self.model.tree.atom_mut(a).style;
            style.set("variant", SVal::Undefined);
            style.set("variantStyle", SVal::Undefined);
            self.model.tree.set_dirty(a);
        }
        for (i, &g) in glyphs.iter().enumerate() {
            let (mut b, mut it) = fonts[i];
            if bold {
                b = enabled;
            } else {
                it = enabled;
            }
            let mut style = self.model.tree.atom(g).style.clone();
            if self.model.tree.atom(g).mode == ParseMode::Text {
                style.set_str("fontSeries", if b { "b" } else { "m" });
                style.set_str("fontShape", if it { "it" } else { "n" });
            } else {
                self.math_font_style(g, &mut style, b, it);
            }
            self.model.tree.atom_mut(g).style = style;
            self.model.tree.set_dirty(g);
        }
        true
    }

    /// A colour on the selection (applyStyle with set): every atom takes it; a script carrier chosen without its base
    /// keeps its base's, so the colour goes on the scripts (c^{\textcolor{red}{3}}).
    fn color_selection(&mut self, key: &str, value: Option<&str>) -> bool {
        if self.model.selection_is_collapsed() {
            return false;
        }
        self.shortcut_buffer_clear();
        let mut style = Style::new();
        let mapped = match value {
            Some(v) if key == "color" => typeset::parse::color::default_color_map(v),
            Some(v) => typeset::parse::color::default_background_color_map(v),
            None => None,
        };
        let verbatim = if key == "color" {
            "verbatimColor"
        } else {
            "verbatimBackgroundColor"
        };
        match (value, mapped) {
            (Some(v), Some(m)) => {
                if m != v {
                    style.set_str(verbatim, v);
                }
                style.set_str(key, &m);
            }
            _ => style.set_str(key, "none"),
        }
        let atoms = self.selected_atoms();
        for &a in &atoms {
            self.model.tree.apply_style(a, &style, false);
        }
        for &a in &atoms {
            let base = left_sibling(&self.model.tree, a);
            let Some(base) =
                base.filter(|b| self.model.tree.is(a, AtomType::Subsup) && !atoms.contains(b))
            else {
                continue;
            };
            let mut next = self.model.tree.atom(a).style.clone();
            for (k, _) in style.entries() {
                match self.model.tree.atom(base).style.get(k) {
                    Some(v) if *v != SVal::Undefined => next.set(k, v.clone()),
                    _ => next.remove(k),
                }
            }
            self.model.tree.atom_mut(a).style = next;
            self.model.tree.set_dirty(a);
        }
        self.paint_detached_scripts(&atoms);
        // the colour is the selection's only: what is typed after it does not take it
        let mut reset = self.default_style.clone();
        reset.remove(verbatim);
        reset.set_str(key, "none");
        self.default_style = reset;
        self.style_bias = StyleBias::None;
        true
    }

    /// A selection that covers only the ^/_ carrier of c^2 painted a glyph-less container: the paint moves onto its
    /// scripts (kernelPaintDetachedScripts).
    fn paint_detached_scripts(&mut self, atoms: &[AtomId]) {
        for &script in atoms {
            let tree = &self.model.tree;
            let detached = tree.is(script, AtomType::Subsup)
                && !left_sibling(tree, script).is_some_and(|l| atoms.contains(&l))
                && (tree.atom(script).style.has("color")
                    || tree.atom(script).style.has("backgroundColor"));
            if !detached {
                continue;
            }
            let mut paint = Style::new();
            for key in ["color", "backgroundColor"] {
                if let Some(v) = tree
                    .atom(script)
                    .style
                    .get(key)
                    .filter(|v| **v != SVal::Undefined)
                {
                    paint.set(key, v.clone());
                }
            }
            for child in crate::structures::children(tree, script, self.model.fraction_order) {
                if self.model.tree.is(child, AtomType::First) {
                    continue;
                }
                let merged = self.model.tree.atom(child).style.merged(&paint);
                self.model.tree.atom_mut(child).style = merged;
                self.model.tree.set_dirty(child);
            }
            let style = &mut self.model.tree.atom_mut(script).style;
            style.set("color", SVal::Undefined);
            style.set("backgroundColor", SVal::Undefined);
            self.model.tree.set_dirty(script);
        }
    }

    /// A style button on the selection, one step of the history (rowEdits.ts with the kernel's commands).
    pub fn style_selection(&mut self, style: SelectionStyle) -> bool {
        let before = self.snapshot();
        let (anchor, position) = (self.model.anchor(), self.model.position());
        let changed = match &style {
            SelectionStyle::Bold => self.toggle_selection_font(true),
            SelectionStyle::Italic => self.toggle_selection_font(false),
            SelectionStyle::Color(v) => self.color_selection("color", v.as_deref()),
            SelectionStyle::Background(v) => self.color_selection("backgroundColor", v.as_deref()),
        };
        if changed {
            self.model.set_selection(anchor, position);
            self.relayout();
            self.record(before, crate::history::EditKind::Replace);
        }
        changed
    }
}
