//! Symbols: math codes and \mathchardefs, bm's bold, LaTeX's recorded math lists (templates), the package
//! symbol fonts and characters LaTeX does not define. Ported from ui/kernel/src/layout/adapter-math.ts.

use super::tables::{fam, Ctx, BASE_CTX, LOWER_GREEK, PMB_STEP, UPPER_GREEK};
use super::{entry_of, noad_item, style_item, tg, Adapter};
use crate::commands::{self, Draw, Font, Symbol};
use crate::mlist_json::MlistJson;
use crate::noads::{
    box_field, char_field, mlist_field, new_noad, ChoiceItem, Field, MItem, Noad, DISPLAY_STYLE,
    EMPTY, LEFT_NOAD, MATH_CHAR, ORD_NOAD, REL_NOAD, SCRIPT_SCRIPT_STYLE, SCRIPT_STYLE, SUB_MLIST,
    TEXT_STYLE,
};
use crate::nodes::{new_kern, Node, Tag};
use crate::pack::hpack_natural;
use crate::parse::AtomId;
use crate::render::data::Template;

impl<'a> Adapter<'a> {
    /// \mathcode / \mathchar value to a noad (tex.web 1155 set_math_char); a choice item for bm's bold forms.
    pub fn math_char(&self, code: i64, ctx: Ctx, tag: Tag) -> MItem {
        let mut cls = (code >> 12) & 7;
        let mut f = (code >> 8) & 15;
        let ch = code & 255;
        if cls == 7 {
            if ctx.fam >= 0 {
                f = ctx.fam;
            }
            cls = 0;
        }
        if ctx.bold {
            let b = self.bold_family(f);
            let has_boldmath = self
                .eng
                .data
                .profile
                .boldmath
                .as_ref()
                .is_some_and(|m| m.contains_key(&f.to_string()));
            if b == f && !ctx.boldmath && has_boldmath {
                return self.boldmath_char(cls, f, ch, tag);
            }
            if b == f && !ctx.boldmath {
                return noad_item(self.poor_mans_bold_char(cls, f, ch, tag));
            }
            f = b;
        }
        let mut n = new_noad(ORD_NOAD + cls as u8, tag);
        n.nucleus = self
            .letter_field(f, ch)
            .unwrap_or_else(|| char_field(f, ch));
        noad_item(n)
    }

    fn choice(&self, tag: Tag, make: &dyn Fn(i64) -> Vec<MItem>) -> ChoiceItem {
        ChoiceItem {
            display: make(DISPLAY_STYLE),
            text: make(TEXT_STYLE),
            script: make(SCRIPT_STYLE),
            script_script: make(SCRIPT_SCRIPT_STYLE),
            tag,
        }
    }

    /// bm.sty for a character whose family has no bold family: the character in the bold math version, in a
    /// \mathchoice of boxes (\bm@mchoice). A choice item, not a noad: scripts start a new ord noad.
    pub fn boldmath_char(&self, cls: i64, f: i64, ch: i64, tag: Tag) -> MItem {
        let make = |style: i64| {
            let mut n = new_noad(ORD_NOAD + cls as u8, tag);
            n.nucleus = char_field(f, ch);
            let b = self.math_box_in(
                vec![style_item(style, tag), noad_item(n)],
                TEXT_STYLE,
                tag,
                &self.eng.bold_env,
            );
            vec![noad_item(self.box_noad(b, tag))]
        };
        MItem::Choice(Box::new(self.choice(tag, &make)))
    }

    /// bm.sty for a character that has no bold font at all (poor man's bold, \bm@pmb@@): the character three times,
    /// the second raised, each .4mu right of the one before, in a \mathchoice; the class stays.
    pub fn poor_mans_bold_char(&self, cls: i64, f: i64, ch: i64, tag: Tag) -> Noad {
        let make = |style: i64| {
            let k = self
                .math_box(
                    vec![style_item(style, tag), self.mu_kern(PMB_STEP, tag)],
                    TEXT_STYLE,
                    tag,
                )
                .width;
            let copy = || {
                let mut n = new_noad(ORD_NOAD + cls as u8, tag);
                n.nucleus = char_field(f, ch);
                self.math_box(vec![style_item(style, tag), noad_item(n)], TEXT_STYLE, tag)
            };
            let first = copy();
            let mut raised = copy();
            raised.shift = -crate::arith::js_round(1.5 * k as f64);
            let w = first.width;
            let b = hpack_natural(
                vec![
                    Node::Box(first),
                    new_kern(k - w, tag),
                    Node::Box(raised),
                    new_kern(k - w, tag),
                    Node::Box(copy()),
                ],
                tag,
            );
            vec![noad_item(self.box_noad(b, tag))]
        };
        let choice = self.choice(tag, &make);
        let mut n = new_noad(ORD_NOAD + if cls == 7 { 0 } else { cls as u8 }, tag);
        n.nucleus = mlist_field(vec![MItem::Choice(Box::new(choice))]);
        n
    }

    /// A letter or digit in the editor's letter font, when one is chosen (the letter families are filled): that
    /// family and the Unicode character. Everything else keeps the TeX fonts.
    pub fn letter_field(&self, f: i64, ch: i64) -> Option<Field> {
        let r = &self.eng.role;
        let face = if f == r.mi || f == r.it {
            0
        } else if f == r.rm {
            1
        } else if f == r.bf {
            2
        } else if f == r.bm {
            3
        } else {
            return None;
        };
        let math_italic = f == r.mi || f == r.bm;
        let (c, group) = if (0x41..=0x5a).contains(&ch) || (0x61..=0x7a).contains(&ch) {
            (char::from_u32(ch as u32), 0)
        } else if (0x30..=0x39).contains(&ch) {
            // the math italic fonts' digits are old-style figures
            (
                if math_italic {
                    None
                } else {
                    char::from_u32(ch as u32)
                },
                2,
            )
        } else if ch <= 0x0a {
            (UPPER_GREEK.chars().nth(ch as usize), 1)
        } else if math_italic && ch <= 0x27 {
            (LOWER_GREEK.chars().nth((ch - 0x0b) as usize), 1)
        } else {
            (None, 0)
        };
        // letter, greek, digit groups: italic, upright, bold, bold italic families from fam::LETTER_IT on
        let to = fam::LETTER_IT + 4 * group + face;
        let c = c?;
        if !self.eng.fams.contains_key(&to) {
            return None;
        }
        Some(char_field(to, c as i64))
    }

    /// bm.sty's group in \bm{...} (\bm@mchoice): the group set in the bold math version in each style.
    pub fn bm_box(&self, a: AtomId, ctx: Ctx, make: &dyn Fn(Ctx) -> Vec<MItem>) -> Noad {
        let tag = tg(a);
        let inner = Ctx {
            boldmath: true,
            ..ctx
        };
        let choice = self.palette(a, &|st| {
            let mut list = vec![style_item(st, tag)];
            list.extend(make(inner));
            let b = self.math_box_in(list, TEXT_STYLE, tag, &self.eng.bold_env);
            vec![noad_item(self.box_noad(b, tag))]
        });
        let mut n = new_noad(ORD_NOAD, tag);
        n.nucleus = mlist_field(vec![choice]);
        n
    }

    /// bm: families with a bold version.
    pub fn bold_family(&self, f: i64) -> i64 {
        if let Some(bold) = &self.eng.data.profile.bold {
            return bold.get(&f.to_string()).copied().unwrap_or(f);
        }
        let r = &self.eng.role;
        if f == r.mi {
            r.bm
        } else if f == r.sy {
            r.bmsy
        } else if f == r.rm {
            r.bf
        } else if f == r.ex && r.bmex != super::tables::NONE {
            r.bmex
        } else {
            f
        }
    }

    /// The name recorded data is looked up by: its entry's (LaTeX's `\|` is `\Vert`), else the name itself
    /// (TeX's internal names: `\relbar`, `\n@tch@r`).
    pub fn recorded_name<'n>(&self, name: &'n str) -> &'n str {
        match entry_of(name) {
            Some(c) => commands::recorded_name(c),
            None => name,
        }
    }

    /// The recorded meaning of a name (`\meaning`), None when LaTeX leaves it undefined.
    pub fn meaning(&self, cmd: &str) -> Option<&'a str> {
        let m = self
            .eng
            .data
            .meanings
            .commands
            .get(self.recorded_name(cmd))?;
        if m == "undefined" {
            None
        } else {
            Some(m.as_str())
        }
    }

    /// The 27-bit \delimiter code in a meaning such as `\delimiter "426830A ` or `\delimiter 69645069 `.
    pub fn delimiter_code_in(&self, m: &str) -> Option<i64> {
        let i = m.find("\\delimiter")?;
        let rest = m[i + "\\delimiter".len()..]
            .strip_prefix(' ')
            .unwrap_or(&m[i + "\\delimiter".len()..]);
        if let Some(hex) = rest.strip_prefix('"') {
            let h: String = hex
                .chars()
                .take_while(|c| c.is_ascii_digit() || ('A'..='F').contains(c))
                .collect();
            if h.is_empty() {
                return self.delimiter_code_in(&m[i + 1..]);
            }
            return i64::from_str_radix(&h, 16).ok();
        }
        let d: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if d.is_empty() {
            return self.delimiter_code_in(&m[i + 1..]);
        }
        d.parse().ok()
    }

    /// The \mathchar code of a command or character, if it is a simple one.
    pub fn math_code_of(&self, key: &str, ctx: Ctx) -> Option<i64> {
        let mut chars = key.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            if (c as u32) < 128 {
                let mut mc = self.eng.data.meanings.mathcode.get(key).copied();
                if ctx.operator {
                    // \newmcodes@ (amsopn): ' * . - / : behave as in text
                    let nm = match c {
                        '\'' => Some(39),
                        '*' => Some(42),
                        '.' => Some(0x613a),
                        '-' => Some(45),
                        '/' => Some(47),
                        ':' => Some(0x603a),
                        _ => None,
                    };
                    if nm.is_some() {
                        mc = nm;
                    }
                }
                return mc.filter(|&m| m != 0x8000);
            }
        }
        let m = self.meaning(key)?;
        if let Some(hex) = m.strip_prefix("\\mathchar\"") {
            if !hex.is_empty()
                && hex
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c))
            {
                return i64::from_str_radix(hex, 16).ok();
            }
        }
        let body = m.strip_prefix("\\protected ").unwrap_or(m);
        let delim_macro = body.strip_prefix("macro:->\\delimiter").is_some_and(|r| {
            r.strip_prefix(' ')
                .unwrap_or(r)
                .starts_with(|c: char| c.is_ascii_digit() || c == '"')
        });
        if delim_macro || m.starts_with("\\delimiter\"") {
            if let Some(code) = self.delimiter_code_in(m) {
                return Some(code >> 12);
            }
        }
        None
    }

    /// Whether a command the parser does not read is drawn from the profile's recording: its entry (a recorded
    /// entry, or a structure written where it reads nothing) has a recorded list or math code.
    pub fn recorded(&self, cmd: &str) -> bool {
        let Some(c) = entry_of(cmd) else {
            return false;
        };
        let name = commands::recorded_name(c);
        self.eng.data.templates.contains_key(name) || self.math_code_of(name, BASE_CTX).is_some()
    }

    /// A symbol LaTeX defines as a macro set inside \bm: each math character in its bold family, or in poor man's
    /// bold when it has none; the class and the limits stay.
    pub fn emboldened(&self, items: Option<Vec<MItem>>, ctx: Ctx) -> Option<Vec<MItem>> {
        let items = items?;
        if !ctx.bold {
            return Some(items);
        }
        Some(
            items
                .into_iter()
                .map(|item| {
                    let MItem::Noad(mut n) = item else {
                        return item;
                    };
                    if !(n.kind >= ORD_NOAD && n.kind < LEFT_NOAD)
                        || n.nucleus.math_type != MATH_CHAR
                    {
                        return MItem::Noad(n);
                    }
                    let (f, ch) = (n.nucleus.fam, n.nucleus.ch);
                    let bold = self.bold_family(f);
                    if bold != f {
                        n.nucleus = self
                            .letter_field(bold, ch)
                            .unwrap_or_else(|| char_field(bold, ch));
                        return MItem::Noad(n);
                    }
                    if ctx.boldmath {
                        return MItem::Noad(n);
                    }
                    let mut pmb =
                        self.poor_mans_bold_char((n.kind - ORD_NOAD) as i64, f, ch, n.tag);
                    pmb.subtype = n.subtype;
                    noad_item(pmb)
                })
                .collect(),
        )
    }

    fn convert(&self, t: &Template, tag: Tag) -> Option<Vec<MItem>> {
        let mut conv = MlistJson::new(&self.eng.cache);
        conv.char_field = Box::new(|f, code| {
            self.letter_field(f, code)
                .unwrap_or_else(|| char_field(f, code))
        });
        // a recorded list the converter cannot rebuild: the caller's fallback draws the command
        conv.convert(&t.mathlist, &t.fontids, tag).ok()
    }

    /// The recorded math list of a name (latex-templates.json).
    pub fn template(&self, key: &str, tag: Tag) -> Option<Vec<MItem>> {
        self.convert(self.eng.data.templates.get(self.recorded_name(key))?, tag)
    }

    /// The recorded list of a one-argument command applied to x (latex-onearg.json).
    pub fn template1(&self, key: &str, tag: Tag) -> Option<Vec<MItem>> {
        self.convert(self.eng.data.onearg.get(self.recorded_name(key))?, tag)
    }

    /// A one-argument template with its argument in place: the one plain x (math italic, no scripts) in the list is
    /// replaced by the argument's noads, as TeX substitutes #1. None when the list has no such x or more than one.
    pub fn with_argument(
        &self,
        items: Option<Vec<MItem>>,
        arg: &dyn Fn() -> Vec<MItem>,
    ) -> Option<Vec<MItem>> {
        let mut items = items?;
        fn is_x(n: &Noad) -> bool {
            n.kind == ORD_NOAD
                && n.nucleus.math_type == MATH_CHAR
                && n.nucleus.ch == 0x78
                && n.sub.math_type == EMPTY
                && n.sup.math_type == EMPTY
        }
        fn count(list: &[MItem]) -> usize {
            let mut c = 0;
            for item in list {
                let MItem::Noad(n) = item else { continue };
                if !(n.kind >= ORD_NOAD && n.kind < LEFT_NOAD) {
                    continue;
                }
                if is_x(n) {
                    c += 1;
                }
                for f in [
                    Some(&n.nucleus),
                    Some(&n.sup),
                    Some(&n.sub),
                    n.num.as_ref(),
                    n.den.as_ref(),
                ]
                .into_iter()
                .flatten()
                {
                    if f.math_type == SUB_MLIST {
                        if let Some(l) = &f.list {
                            c += count(l);
                        }
                    }
                }
            }
            c
        }
        fn replace(list: &mut Vec<MItem>, arg: &dyn Fn() -> Vec<MItem>) -> bool {
            for i in 0..list.len() {
                let MItem::Noad(n) = &mut list[i] else {
                    continue;
                };
                if !(n.kind >= ORD_NOAD && n.kind < LEFT_NOAD) {
                    continue;
                }
                if is_x(n) {
                    list.splice(i..=i, arg());
                    return true;
                }
                let n = &mut **n;
                for f in [
                    Some(&mut n.nucleus),
                    Some(&mut n.sup),
                    Some(&mut n.sub),
                    n.num.as_mut(),
                    n.den.as_mut(),
                ]
                .into_iter()
                .flatten()
                {
                    if f.math_type == SUB_MLIST {
                        if let Some(l) = &mut f.list {
                            if replace(l, arg) {
                                return true;
                            }
                        }
                    }
                }
            }
            false
        }
        if count(&items) != 1 {
            return None;
        }
        replace(&mut items, arg);
        Some(items)
    }

    pub fn symbol(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        if let Some(sign) = self.exam_zh_sign(a, false) {
            return vec![noad_item(sign)];
        }
        let cmd = self.cmd(a);
        let mut keys: Vec<&str> = Vec::new();
        if !cmd.is_empty() {
            keys.push(cmd);
        }
        if let Some(v) = self.value(a).filter(|v| !v.is_empty() && *v != cmd) {
            keys.push(v);
        }
        self.symbol_by(a, &keys, self.symbol_of(a), ctx)
    }

    /// A symbol atom drawn by these names (its command, its character) and this symbol's data.
    pub fn symbol_by(
        &self,
        a: AtomId,
        keys: &[&str],
        symbol: Option<&Symbol>,
        ctx: Ctx,
    ) -> Vec<MItem> {
        for &key in keys {
            if let Some(mc) = self.math_code_of(key, ctx) {
                return vec![self.math_char(mc, ctx, tg(a))];
            }
            if let Some(tpl) = self.emboldened(self.template(key, tg(a)), ctx) {
                return tpl;
            }
        }
        if let Some(pkg) = symbol.and_then(|s| self.package_symbol(s, ctx, tg(a))) {
            return pkg;
        }
        if let Some(row) = symbol.and_then(|s| self.fallback_row(s.fallback?, ctx, tg(a))) {
            return row;
        }
        self.unknown_symbol(a, ctx, ORD_NOAD)
    }

    /// A symbol's fallback (`\not\equiv`): its commands in a row, each from the profile's recording; None when
    /// one of them has none.
    fn fallback_row(&self, latex: &str, ctx: Ctx, tag: Tag) -> Option<Vec<MItem>> {
        let mut out = Vec::new();
        for name in latex.split('\\').filter(|n| !n.is_empty()) {
            let name = format!("\\{name}");
            match self.math_code_of(&name, ctx) {
                Some(mc) => out.push(self.math_char(mc, ctx, tag)),
                None => out.extend(self.template(&name, tag)?),
            }
        }
        Some(out)
    }

    /// The congruence sign of Chinese geometry (≌, \backcong) and the similarity sign (∽, \backsim), negated after
    /// \not: exam-zh's drawings, as relations; None for any other atom.
    pub fn exam_zh_sign(&self, a: AtomId, negated: bool) -> Option<Noad> {
        let outline = |s: &&Symbol| matches!(s.draw, Draw::Outline { .. });
        let symbol = self
            .symbol_of(a)
            .filter(outline)
            .or_else(|| commands::outline_of_char(self.value(a).unwrap_or("")))?;
        self.outline_sign(symbol, negated, tg(a))
    }

    /// A sign drawn from an outline font (`Draw::Outline`), when the profile has the font.
    pub fn outline_sign(&self, symbol: &Symbol, negated: bool, tag: Tag) -> Option<Noad> {
        let Draw::Outline {
            font: Font::ExamZh,
            code,
            negated: negated_code,
        } = symbol.draw
        else {
            return None;
        };
        if !self.eng.fams.contains_key(&fam::EXAMZH) {
            return None;
        }
        let mut n = new_noad(REL_NOAD, tag);
        n.nucleus = char_field(
            fam::EXAMZH,
            if negated { negated_code } else { code } as i64,
        );
        Some(n)
    }

    /// A symbol of a package the reference preamble loads and LaTeX's own data does not define (stmaryrd,
    /// upgreek), set from the package's font when the profile has it.
    pub fn package_symbol(&self, symbol: &Symbol, ctx: Ctx, tag: Tag) -> Option<Vec<MItem>> {
        let noad = |cls: i64, f: i64, code: i64| {
            let mut n = new_noad(ORD_NOAD + cls as u8, tag);
            n.nucleus = char_field(f, code);
            noad_item(n)
        };
        let family = |font: Font| match font {
            Font::Stmaryrd => Some(fam::STMRY),
            Font::Euler => Some(fam::EUR),
            Font::ExamZh => None,
        };
        match symbol.draw {
            Draw::Glyph {
                font, class, code, ..
            } => {
                let f = family(font).filter(|f| self.eng.fams.contains_key(f))?;
                Some(vec![noad(class as i64, f, code as i64)])
            }
            Draw::Parts(font, parts) => {
                let f = family(font).filter(|f| self.eng.fams.contains_key(f))?;
                let mut out = Vec::new();
                for part in parts {
                    if let Some(code) = self.math_code_of(part.name, ctx) {
                        out.push(self.math_char(code, ctx, tag));
                    } else if let Some(mc) = part.glyph {
                        let mc = mc as i64;
                        out.push(noad(mc >> 8, f, mc & 0xff));
                    } else {
                        out.extend(self.template(part.name, tag).unwrap_or_default());
                    }
                }
                Some(out)
            }
            _ => None,
        }
    }

    /// A symbol LaTeX does not define (e.g. a Chinese character): its character, sized like \text, of the class
    /// `cls`.
    pub fn unknown_symbol(&self, a: AtomId, _ctx: Ctx, cls: u8) -> Vec<MItem> {
        let at = self.at(a);
        let text = at
            .value
            .clone()
            .or_else(|| Some(at.command.clone()).filter(|c| !c.is_empty()))
            .unwrap_or_else(|| "?".into());
        self.unknown_text(&text, tg(a), cls)
    }

    pub fn unknown_text(&self, text: &str, tag: Tag, cls: u8) -> Vec<MItem> {
        let mk = |size: &str| {
            let mut n = new_noad(ORD_NOAD, tag);
            let id = self.text_id(&self.eng.text.rm, "m", "n", size);
            n.nucleus = box_field(self.text_box(text, &id, tag));
            vec![noad_item(n)]
        };
        let s = &self.eng.text.sizes;
        let choice = ChoiceItem {
            display: mk(&s[0]),
            text: mk(&s[0]),
            script: mk(&s[1]),
            script_script: mk(&s[2]),
            tag,
        };
        let item = MItem::Choice(Box::new(choice));
        if cls == ORD_NOAD {
            return vec![noad_item(self.group_noad(vec![item], tag))];
        }
        let mut n = new_noad(cls, tag);
        n.nucleus = mlist_field(vec![item]);
        vec![noad_item(n)]
    }
}
