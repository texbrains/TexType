//! Tokens as MathJax makes them: a symbol's element from its class and character, digits and a decimal point as one
//! `mn`, the letters of a math alphabet as one `mi`, text as `mtext`, and `mathvariant` from the atom's style.

use super::{tables, El, Writer};
use crate::commands::Class;
use crate::parse::{AtomId, AtomType, ParseMode};

/// The `mathvariant` of a math alphabet and weight (the atom's style `variant` and `variantStyle`), None for the
/// default of the token.
pub fn variant(variant: Option<&str>, style: Option<&str>) -> Option<&'static str> {
    let bold = matches!(style, Some("bold" | "bolditalic"));
    let italic = matches!(style, Some("italic" | "bolditalic"));
    Some(match variant {
        Some("double-struck") => "double-struck",
        Some("calligraphic" | "script") if bold => "bold-script",
        Some("calligraphic" | "script") => "script",
        Some("fraktur") if bold => "bold-fraktur",
        Some("fraktur") => "fraktur",
        Some("sans-serif") if bold => "bold-sans-serif",
        Some("sans-serif") if italic => "sans-serif-italic",
        Some("sans-serif") => "sans-serif",
        Some("monospace") => "monospace",
        _ if bold && italic => "bold-italic",
        _ if bold => "bold",
        _ if italic => "italic",
        Some("normal" | "main") if style == Some("up") => "normal",
        _ => return None,
    })
}

/// A character MathJax writes as a plain `mi` (math italic, or the character's own shape).
fn plain_identifier(ch: char) -> bool {
    ch.is_ascii_alphabetic()
        || ('\u{3b1}'..='\u{3c9}').contains(&ch)
        || "ϵϑϕϖϱϰϝ∂ℓıȷ∄▲ℏℲ⅁℧¥◻◼®▼✓╱∡∢◊⧫∁✠ℶℸℷ⅄ϙϘϡϠ′▽‵".contains(ch)
}

impl<'a> Writer<'a> {
    /// The `mathvariant` of an atom's style.
    pub fn variant_of(&self, a: AtomId) -> Option<&'static str> {
        let st = &self.tree.atom(a).style;
        variant(st.str("variant"), st.str("variantStyle"))
    }

    /// The key of the math alphabet run an atom belongs to (`\mathbf{...}`: one group), None outside one.
    pub fn alphabet_run_key(&self, a: AtomId) -> Option<String> {
        if self.ad.mode(a) != ParseMode::Math || self.tree.is(a, AtomType::First) {
            return None;
        }
        let st = &self.tree.atom(a).style;
        // the AMS symbol fonts are no math alphabet
        let variant = st.str("variant").filter(|v| *v != "ams")?;
        Some(format!(
            "{variant}|{}",
            st.str("variantStyle").unwrap_or("")
        ))
    }

    /// Digits with a decimal point at the start of `atoms` as one `mn` (MathJax's number pattern), and how many
    /// atoms it took.
    pub fn number(&self, atoms: &[AtomId]) -> Option<(El, usize)> {
        let digit = |a: AtomId| -> Option<char> {
            let at = self.tree.atom(a);
            if at.mode != ParseMode::Math
                || at.type_ != Some(AtomType::Mord)
                || !at.command.is_empty() && at.command != *at.value.as_ref()?
                || self.ad.has_scripts(a)
            {
                return None;
            }
            let mut chars = at.value.as_deref()?.chars();
            let ch = chars.next()?;
            (chars.next().is_none() && (ch.is_ascii_digit() || ch == '.')).then_some(ch)
        };
        let style = |a: AtomId| self.variant_of(a);
        let first = atoms[0];
        let mut text = String::new();
        let mut point = false;
        let mut n = 0;
        for &a in atoms {
            let Some(ch) = digit(a) else { break };
            if style(a) != style(first)
                || self.color_of(a) != self.color_of(first)
                || self.argument(a) != self.argument(first)
            {
                break;
            }
            if ch == '.' {
                if point {
                    break;
                }
                // a point needs digits before it, or one after it
                let next_digit = atoms
                    .get(n + 1)
                    .and_then(|&b| digit(b))
                    .is_some_and(|c| c.is_ascii_digit());
                if text.is_empty() && !next_digit {
                    break;
                }
                point = true;
            }
            text.push(ch);
            n += 1;
        }
        if text.is_empty() || text == "." {
            return None;
        }
        let mut el = El::token("mn", text);
        if let Some(v) = style(first).filter(|v| *v != "normal") {
            el.set("mathvariant", v);
        }
        Some((el, n))
    }

    /// Letters of a math alphabet in a row as one `mi` (MathJax's multi-letter identifier), and how many atoms it
    /// took; None for fewer than two.
    pub fn word(&self, atoms: &[AtomId]) -> Option<(El, usize)> {
        let letter = |a: AtomId| -> Option<char> {
            let at = self.tree.atom(a);
            if at.type_ != Some(AtomType::Mord)
                || !at.command.is_empty() && at.command != *at.value.as_ref()?
            {
                return None;
            }
            let mut chars = at.value.as_deref()?.chars();
            let ch = chars.next()?;
            (chars.next().is_none() && ch.is_ascii_alphabetic()).then_some(ch)
        };
        let first = atoms[0];
        let mut text = String::new();
        let mut n = 0;
        for (i, &a) in atoms.iter().enumerate() {
            let Some(ch) = letter(a) else { break };
            if self.variant_of(a) != self.variant_of(first)
                || self.argument(a) != self.argument(first)
            {
                break;
            }
            text.push(ch);
            n += 1;
            // a letter with scripts ends the identifier, which takes them
            if self.ad.has_scripts(a)
                || i + 1 < atoms.len() && self.tree.is(atoms[i + 1], AtomType::Subsup)
            {
                break;
            }
        }
        if n < 2 {
            return None;
        }
        let mut el = El::token("mi", text);
        match self.variant_of(first) {
            Some("normal") | None => el.set("data-mjx-auto-op", "false"),
            Some(v) => el.set("mathvariant", v),
        }
        let last = atoms[n - 1];
        if self.ad.has_scripts(last) {
            el = self.scripted(last, el);
        }
        Some((el, n))
    }

    /// A symbol atom (`mord` ... `mop`): its token by class and character.
    pub fn symbol(&self, a: AtomId) -> El {
        let at = self.tree.atom(a);
        let value = at.value.as_deref().unwrap_or("");
        let class = self
            .ad
            .symbol_of(a)
            .map(|s| s.class)
            .unwrap_or(match at.type_ {
                Some(AtomType::Mbin) => Class::Bin,
                Some(AtomType::Mrel) => Class::Rel,
                Some(AtomType::Mopen) => Class::Open,
                Some(AtomType::Mclose) => Class::Close,
                Some(AtomType::Mpunct) => Class::Punct,
                Some(AtomType::Minner) => Class::Inner,
                Some(AtomType::Mop) => Class::Op,
                _ => Class::Ord,
            });
        let text: String = value.chars().map(tables::word_char).collect();
        // a character typed as itself that the table does not know, or an ordinary symbol typed as its character:
        // MathJax's token for it by its range
        let unknown = (at.command.is_empty() || at.command == value) && !text.is_ascii();
        // (a typed character outside MathJax's operator ranges, `×` in Latin-1, is never an operator there)
        let typed = self.tree.typed.contains(&a)
            && !text.is_ascii()
            && (class == Class::Ord
                || text
                    .chars()
                    .next()
                    .is_some_and(|c| tables::other(c).0 != "mo"));
        if (unknown || typed) && text.chars().count() == 1 {
            // a character of an upright range (CJK) has no math italic: upright in \mathit, as MathJax sets it
            if text.chars().next().is_some_and(|c| tables::other(c).1)
                && self.variant_of(a) == Some("italic")
            {
                return other(&text);
            }
            return self.styled(a, other(&text));
        }
        // a prime typed as `'` (no command of its own): MathJax's pseudo-script
        if text == "\u{2032}" && at.verbatim_latex.is_none() && !self.tree.typed.contains(&a) {
            return El::token("mo", text);
        }
        let mut el = token(&text, class);
        // amssymb's \varnothing: MathJax's alternate empty set, a plain identifier
        if text == "\u{2205}" && self.ad.symbol_of(a).is_some_and(|s| s.ams) {
            el = El::token("mi", text.clone());
        }
        // an upright letter of a package font (upgreek's Euler): upright in Word too
        if let Some(crate::commands::Symbol {
            draw:
                crate::commands::Draw::Glyph {
                    font: crate::commands::Font::Euler,
                    ..
                },
            ..
        }) = self.ad.symbol_of(a)
        {
            el.set("mathvariant", "normal");
        }
        self.styled(a, el)
    }

    /// A token with the atom's math alphabet or weight.
    pub fn styled(&self, a: AtomId, mut el: El) -> El {
        let Some(v) = self.variant_of(a) else {
            return el;
        };
        let symbols = self.ad.bold(a) == Some(crate::layout::Bold::Symbols) && v == "bold";
        if el.name == "mrow" && el.kids.len() == 1 {
            let kid = el.kids.pop().expect("one token");
            el.kids.push(self.styled(a, kid));
            return el;
        }
        match el.name {
            // bold symbols (`\bm`): a math italic letter in bold italic, an upright one in bold
            "mi" if symbols => {
                let upright =
                    el.get("mathvariant") == Some("normal") || el.text.chars().count() > 1;
                el.set("mathvariant", if upright { "bold" } else { "bold-italic" });
            }
            // a one-character identifier is italic by default (MathJax drops the attribute)
            // MathJax's \mathit leaves a symbol command's identifier as it is, except an upright Greek capital
            "mi" if v == "italic"
                && self.tree.atom(a).command.starts_with('\\')
                && !el.text.is_ascii()
                && !el
                    .text
                    .chars()
                    .all(|c| ('\u{391}'..='\u{3a9}').contains(&c)) =>
            {
                el.attrs.retain(|(n, _)| *n != "mathvariant")
            }
            "mi" => el.set("mathvariant", v),
            "mn" if v != "normal" => el.set("mathvariant", v),
            "mo" if v != "normal" => el.set("mathvariant", tables::operator_variant(v)),
            _ => {}
        }
        el
    }

    /// The text of a text atom, a braced group in text included.
    fn text_of(&self, a: AtomId, out: &mut String) {
        match self.ad.value(a) {
            Some(v) => out.push_str(v),
            None => {
                for x in self.ad.visible(self.body(a)) {
                    self.text_of(x, out);
                }
            }
        }
    }

    /// The key of a text run: atoms of one key share one `mtext`.
    pub fn text_key(&self, a: AtomId) -> String {
        let s = |k: &str| self.ad.style_str(a, k).unwrap_or("").to_string();
        format!("{}|{}|{}", s("fontSeries"), s("fontShape"), s("fontFamily"))
    }

    /// Text atoms as `mtext` (spaces at its ends as no-break spaces, as MathJax keeps them).
    pub fn text_run(&self, run: &[AtomId]) -> Vec<El> {
        let mut values = String::new();
        for &a in run {
            self.text_of(a, &mut values);
        }
        // MathJax's text: a space takes the white space after it; white space at either end is one no-break space;
        // a no-break space (`~`, `\ `) is fixed and stays
        let space = |c: char| c != '\u{a0}' && crate::parse::js::is_js_space(c);
        let mut text = String::new();
        let mut chars = values.chars().peekable();
        while let Some(ch) = chars.next() {
            if matches!(ch, ' ' | '\t' | '\r' | '\n') {
                text.push(' ');
                while chars.next_if(|&c| space(c)).is_some() {}
            } else {
                text.push(ch);
            }
        }
        if text.is_empty() {
            return Vec::new();
        }
        let start = text.len() - text.trim_start_matches(space).len();
        if start > 0 {
            text.replace_range(..start, "\u{a0}");
        }
        let end = text.trim_end_matches(space).len();
        if end < text.len() {
            text.replace_range(end.., "\u{a0}");
        }
        let mut el = El::token("mtext", text);
        let s = |k: &str| self.ad.style_str(run[0], k);
        let bold = s("fontSeries") == Some("b");
        let italic = matches!(s("fontShape"), Some("it" | "sl"));
        let v = match s("fontFamily") {
            Some("monospace") => Some("monospace"),
            Some("sans-serif") if bold => Some("bold-sans-serif"),
            Some("sans-serif") => Some("sans-serif"),
            _ if bold && italic => Some("bold-italic"),
            _ if bold => Some("bold"),
            _ if italic => Some("italic"),
            _ => None,
        };
        if let Some(v) = v {
            el.set("mathvariant", v);
        }
        vec![el]
    }
}

/// A character MathJax reads as itself (`Other`): its range's token; an operator of no class of its own in an
/// ordinary group.
fn other(text: &str) -> El {
    let ch = text.chars().next().expect("one character");
    match tables::other(ch) {
        ("mi", true) => El::token("mi", text).attr("mathvariant", "normal"),
        ("mo", _) if ('\u{2061}'..='\u{2064}').contains(&ch) => El::token("mo", text),
        ("mo", _)
            if tables::stretchy(ch)
                && !('\u{300}'..='\u{36f}').contains(&ch)
                && !('\u{23dc}'..='\u{23e1}').contains(&ch) =>
        {
            El::token("mo", text).attr("stretchy", "false")
        }
        ("mo", _) if tables::stretchy(ch) => {
            El::class_row("ORD", vec![El::token("mo", text).attr("stretchy", "false")])
        }
        ("mo", _) => El::class_row("ORD", vec![El::token("mo", text)]),
        (name, _) => El::token(name, text),
    }
}

/// A symbol's token from its text and class, as MathJax's symbol tables make it.
pub fn token(text: &str, class: Class) -> El {
    let mut chars = text.chars();
    let one = chars.next().filter(|_| chars.next().is_none());
    // an ordinary or fence bar is MathJax's `|`
    let fence = |c: char| match c {
        '\u{2223}' if matches!(class, Class::Ord | Class::Open | Class::Close) => '|',
        _ => c,
    };
    let owned: String = text.chars().map(fence).collect();
    let text = owned.as_str();
    let one = one.map(fence);
    match class {
        Class::Ord => match one {
            Some(ch) if ch.is_ascii_digit() => El::token("mn", text),
            Some(ch) if plain_identifier(ch) => El::token("mi", text),
            Some('|') => El::token("mo", text)
                .attr("data-mjx-texclass", "ORD")
                .attr("stretchy", "false"),
            Some('‖' | '∥') => El::token("mo", text).attr("data-mjx-texclass", "ORD"),
            // MathJax's macros that are \mathord{...} of an operator
            Some('/' | '@' | '£' | '⋮' | '⟅' | '⟆' | '"' | '″' | '‶') => {
                El::class_row("ORD", vec![El::token("mo", text)])
            }
            Some('√') => {
                El::class_row("ORD", vec![El::token("mo", text).attr("stretchy", "false")])
            }
            Some('.' | '?' | '!' | '⏐' | '⎪' | '▱') => El::token("mo", text),
            Some('\u{a0}') => El::token("mtext", text),
            _ if text.chars().all(|c| c.is_ascii_alphabetic()) && !text.is_empty() => {
                El::token("mi", text)
            }
            _ => El::token("mi", text).attr("mathvariant", "normal"),
        },
        Class::Open | Class::Close => match one {
            Some('{' | '}' | '⟨' | '⟩' | '⌊' | '⌋' | '⌈' | '⌉' | '⟮' | '⟯' | '⎰' | '⎱') => {
                El::token("mo", text)
                    .attr("fence", "false")
                    .attr("stretchy", "false")
            }
            _ => El::token("mo", text).attr("stretchy", "false"),
        },
        Class::Op if one.is_some_and(|c| "⨅⨟⫼".contains(c)) => {
            El::class_row("OP", vec![El::token("mo", text)])
        }
        Class::Op => El::token("mo", text).attr("data-mjx-texclass", "OP"),
        Class::Space => El::token("mtext", "\u{a0}"),
        Class::Rel
            if one.is_some_and(tables::stretchy)
                && !one.is_some_and(|c| "↤↯⇽⇾⇿⟻⟽⟾".contains(c)) =>
        {
            El::token("mo", text).attr("stretchy", "false")
        }
        Class::Rel if matches!(one, Some('¬' | '△')) => {
            El::token("mi", text).attr("mathvariant", "normal")
        }
        Class::Rel if one.is_some_and(|c| "⇸∆∷≌≝≞≟⊄⊅⊶⊷⤀⤆⤇⤔⤖⤗⥰⪦⪧↤↯⇽⇾⇿⟻⟽⟾".contains(c)) => {
            El::class_row("REL", vec![El::token("mo", text)])
        }
        _ => El::token("mo", text),
    }
}
