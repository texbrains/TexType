//! The structure kinds: one exhaustive match, as the layout dispatches (`layout::atoms::command_atom`,
//! `layout::packages`). A new kind does not compile without its MathML; a new command of a kind needs nothing.
//! Kinds whose atoms have a type of their own (fractions, radicals, accents ...) are written by `atoms`.

use super::atoms::{apply_function, class_token};
use super::{tables, El, Writer};
use crate::commands::kinds::{
    Dots, ExtArrows, FillPiece, Limits as EntryLimits, MathStyle, OverPicture, Space, Stack,
};
use crate::commands::{Class, Command, Draw, MathMl, Structure, What};
use crate::noads::MItem;
use crate::nodes::{Node, MU_GLUE};
use crate::parse::atom::AtomKind;
use crate::parse::{AtomId, AtomType, BranchName, ParseMode};

/// An entry's class as MathJax's TeX class name.
pub fn class_name(class: Class) -> &'static str {
    match class {
        Class::Ord | Class::Space => "ORD",
        Class::Op => "OP",
        Class::Bin => "BIN",
        Class::Rel => "REL",
        Class::Open => "OPEN",
        Class::Close => "CLOSE",
        Class::Punct => "PUNCT",
        Class::Inner => "INNER",
    }
}

impl<'a> Writer<'a> {
    /// An atom laid out by its entry's kind; None for an atom written by its type.
    pub fn kind_atom(&self, a: AtomId) -> Option<Vec<El>> {
        if let Some(entry) = self.ad.entry(a) {
            if entry.mathml.is_some() {
                return Some(self.override_of(a, entry));
            }
        }
        if let Some(symbol) = self.ad.symbol_of(a) {
            match symbol.draw {
                Draw::Dots(dots) => return Some(vec![self.dots(a, dots, symbol.char)]),
                Draw::Primes(n) => {
                    let text = match n {
                        1 => "\u{2032}",
                        2 => "\u{2033}",
                        3 => "\u{2034}",
                        _ => "\u{2057}",
                    };
                    return Some(vec![El::token("mo", text)]);
                }
                _ => {}
            }
        }
        let kind = self.kind_of(a)?;
        let body = self.body(a);
        let list = || self.list(body);
        Some(match kind {
            // written by the atom's type
            Structure::Operator { .. }
            | Structure::BigOperator { .. }
            | Structure::Radical
            | Structure::Fraction(_)
            | Structure::Middle
            | Structure::SizedDelimiter { .. }
            | Structure::Phantom { .. }
            | Structure::Smash
            | Structure::Lap { .. }
            | Structure::Accent { .. }
            | Structure::WideAccent
            | Structure::Enclose
            | Structure::Cancel { .. }
            | Structure::BBox
            | Structure::Boxed
            | Structure::FrameColorBox
            | Structure::Chemistry { .. } => return None,
            // `\unicode{65}`, `\char`: the character as text
            Structure::CharCode => {
                let code = match self.tree.atom(a).args.as_ref().and_then(|x| x.first()) {
                    Some(Some(crate::parse::Argument::Value(v))) => match v.kind {
                        crate::parse::types::ValueKind::Number { number, .. } => {
                            char::from_u32(number as u32)
                        }
                        _ => None,
                    },
                    _ => None,
                };
                // no character code: the ❓ the command's own fallback writes
                let ch = code.unwrap_or('\u{2753}');
                vec![El::token("mtext", ch.to_string())]
            }
            Structure::Space(_) => self.space_of(a).into_iter().collect(),
            Structure::MathOperator => vec![El::class_row("OP", list())],
            Structure::OperatorName { .. } => vec![self.operator_name(a)],
            Structure::MathClass(class) => vec![El::class_row(class_name(class), list())],
            Structure::Negation { equals } => self.negation(a, equals),
            Structure::Style { .. }
            | Structure::UnicodeAlphabet(_)
            | Structure::FontSetting { .. }
            | Structure::Bold { .. }
            | Structure::Color { .. }
            | Structure::ColorBox
            | Structure::Text
            | Structure::Emphasis { .. }
            | Structure::Wrapped { .. }
            | Structure::Tooltip { .. }
            | Structure::Annotation { .. }
            | Structure::Raise { .. }
            | Structure::Slot
            | Structure::Register
            | Structure::Pmb
            | Structure::Bbm
            | Structure::ChemSpace
            | Structure::ChemLap => {
                if body.is_none() && self.ad.value(a).is_some() {
                    return None;
                }
                list()
            }
            Structure::MathChoice => {
                // the argument for the formula's style (display or text)
                let pick = usize::from(!self.display);
                match self.tree.atom(a).args.as_ref().and_then(|x| x.get(pick)) {
                    Some(Some(
                        crate::parse::Argument::Group(atoms) | crate::parse::Argument::Atoms(atoms),
                    )) => self.list(Some(atoms)),
                    _ => Vec::new(),
                }
            }
            Structure::Size(size) => vec![El::new("mstyle")
                .attr("mathsize", tables::size(size))
                .with(list())],
            Structure::TextBox { frame: true, .. } => {
                vec![El::new("menclose").attr("notation", "box").with(list())]
            }
            Structure::TextBox { frame: false, .. } => vec![El::new("mstyle")
                .attr("displaystyle", "false")
                .attr("scriptlevel", "0")
                .with(list())],
            Structure::MathStyle(style) => {
                let (display, level) = match style {
                    MathStyle::Display => ("true", "0"),
                    MathStyle::Text => ("false", "0"),
                    MathStyle::Script => ("false", "1"),
                    MathStyle::ScriptScript => ("false", "2"),
                };
                vec![El::new("mstyle")
                    .attr("displaystyle", display)
                    .attr("scriptlevel", level)
                    .with(list())]
            }
            Structure::Rule => vec![self.rule(a)],
            Structure::Line { under } => {
                let mark = El::token("mo", "\u{2015}").attr("accent", "true");
                let name = if under { "munder" } else { "mover" };
                vec![El::new(name).with(vec![self.row(body), mark])]
            }
            Structure::Stack(stack) => vec![self.stack(a, stack)],
            Structure::Arc { under } => {
                let mark = El::token("mo", if under { "\u{23dd}" } else { "\u{23dc}" });
                let name = if under { "munder" } else { "mover" };
                vec![El::new(name).with(vec![self.row(body), mark])]
            }
            Structure::UnderTilde => {
                vec![El::new("munder").with(vec![self.row(body), El::token("mo", "\u{223c}")])]
            }
            Structure::TextAccent { .. } => return None,
            Structure::CancelTo => {
                let value = self.arg(self.branch(a, BranchName::Above));
                let strike = El::new("menclose")
                    .attr(
                        "notation",
                        "updiagonalstrike updiagonalarrow northeastarrow",
                    )
                    .with(vec![self.row(body)]);
                let value = El::new("mpadded")
                    .attr("depth", "-.1em")
                    .attr("height", "+.1em")
                    .attr("voffset", ".1em")
                    .with(vec![value]);
                vec![El::new("msup").with(vec![strike, value])]
            }
            Structure::OverArrow { under, picture, .. } => vec![self.over_arrow(a, under, picture)],
            Structure::ExtensibleArrow(arrows) => vec![self.extensible_arrow(a, arrows)],
            Structure::Bracket { under } => {
                let mark = El::token("mo", if under { "\u{23b5}" } else { "\u{23b4}" });
                let name = if under { "munder" } else { "mover" };
                vec![El::class_row(
                    "OP",
                    vec![El::new(name).with(vec![self.row(body), mark])],
                )]
            }
            Structure::Indices { .. } | Structure::Tensor { .. } => self.tensor(a),
            Structure::ChemArrow => vec![self.chem_arrow(a)],
            Structure::DisplayLines | Structure::Substack => list(),
            // a tag where no display line takes it: after a quad, as the picture draws it (a display's own tag is
            // written by `formula`)
            Structure::Tag { parens } => vec![
                El::new("mspace").attr("width", "1em"),
                El::token("mtext", self.tag_text(a, parens)),
            ],
            Structure::Label | Structure::NoTag => Vec::new(),
            Structure::Intertext { .. } => self.text_run(&self.ad.visible(body)),
            Structure::Modulo { parens, word } => self.modulo(a, parens, word),
            Structure::Sideset => self.sideset(a),
            Structure::Dots(dots) => vec![self.dots(a, dots, None)],
            Structure::CenteredColon => vec![El::class_row("REL", vec![El::token("mo", ":")])],
            Structure::Placeholder => vec![El::token("mi", "")],
            Structure::LengthSetting { .. }
            | Structure::MacroDefinition { .. }
            | Structure::TableRule(_)
            | Structure::Cell(_) => Vec::new(),
        })
    }

    /// An entry's own MathML (`Command::mathml`).
    pub fn override_of(&self, a: AtomId, entry: &'static Command) -> Vec<El> {
        match entry.mathml {
            Some(MathMl::Token {
                element,
                text,
                limits,
            }) => {
                let mut el = El::token(element.name(), text);
                if limits {
                    el.set("data-mjx-texclass", "OP");
                    el.set("movablelimits", "true");
                }
                vec![self.styled(a, el)]
            }
            Some(MathMl::As(latex)) => self.written_as(latex),
            None => {
                let ch = match &entry.what {
                    What::Symbol(s) | What::Character(s) => s.char,
                    _ => None,
                };
                vec![ch.map_or_else(
                    || El::token("mi", self.ad.value(a).unwrap_or("")),
                    |c| class_token(&c.to_string(), Class::Ord),
                )]
            }
        }
    }

    /// The MathML of other LaTeX (an entry's `MathMl::As`), read in the formula's mode.
    fn written_as(&self, latex: &str) -> Vec<El> {
        let options = crate::parse::ParseOptions {
            default_mode: if self.display {
                crate::parse::DefaultMode::Math
            } else {
                crate::parse::DefaultMode::InlineMath
            },
            ..Default::default()
        };
        let tree = crate::parse::parse_for_layout(latex, &options);
        let ad = crate::layout::Adapter::new(self.ad.eng, &tree);
        let w = Writer {
            tree: &tree,
            ad: &ad,
            display: self.display,
        };
        w.list(tree.branch(tree.root, BranchName::Body).map(Vec::as_slice))
    }

    /// A space: its width in em from the recorded list (a named space) or the argument.
    pub fn space_of(&self, a: AtomId) -> Option<El> {
        let at = self.tree.atom(a);
        if let AtomKind::Spacing {
            width: Some(width), ..
        } = &at.kind
        {
            let mu = matches!(
                self.kind_of(a),
                Some(Structure::Space(Space::Value { mu: true }))
            );
            return Some(if mu {
                let w = self.ad.dimen_of(Some(width), "mu");
                El::new("mspace").attr("width", tables::em(w as f64 / 65536.0 / 18.0))
            } else {
                El::new("mspace").attr(
                    "width",
                    crate::parse::registers::serialize_latex_value(Some(width)).unwrap_or_default(),
                )
            });
        }
        if matches!(
            self.kind_of(a),
            Some(Structure::Space(Space::NoBreak | Space::Root { .. }))
        ) {
            return None;
        }
        let items = self.ad.template(&at.command, None)?;
        let mut em = 0.0;
        for item in &items {
            match item {
                MItem::Node(Node::Glue(g)) if g.subtype == MU_GLUE => {
                    em += g.spec.width as f64 / 65536.0 / 18.0
                }
                MItem::Node(Node::Glue(g)) => em += g.spec.width as f64 / 65536.0 / 10.0,
                MItem::Node(Node::Kern(k)) if k.subtype == MU_GLUE => {
                    em += k.width as f64 / 65536.0 / 18.0
                }
                MItem::Node(Node::Kern(k)) => em += k.width as f64 / 65536.0 / 10.0,
                _ => {}
            }
        }
        // a space of no width in math (`\space` is a text space): MathJax's no-break space
        if em == 0.0 {
            return Some(El::token("mtext", "\u{a0}"));
        }
        Some(
            El::new("mstyle")
                .attr("scriptlevel", "0")
                .with(vec![El::new("mspace").attr("width", tables::em(em))]),
        )
    }

    /// `\operatorname{name}`: one identifier of the operator class, or a row of that class.
    fn operator_name(&self, a: AtomId) -> El {
        let atoms = self.ad.visible(self.body(a));
        let same_argument = atoms
            .windows(2)
            .all(|w| self.argument(w[0]) == self.argument(w[1]));
        let mut kids = Vec::new();
        let mut i = 0;
        while i < atoms.len() {
            // a style command's argument inside the name (`\mathrm{x}`): one ordinary group, as MathJax reads it
            let argument = self.argument(atoms[i]);
            if argument.is_some() && !same_argument && self.ad.mode(atoms[i]) == ParseMode::Math {
                let j = self.run_end(&atoms, i, |b| self.ad.mode(b) == ParseMode::Math);
                let mut inner = Vec::new();
                self.atoms_into(&atoms[i..j], &mut inner, true, None);
                kids.push(El::class_row("ORD", inner));
                i = j;
                continue;
            }
            if let Some((el, n)) = self.word(&atoms[i..]) {
                kids.push(el);
                i += n;
                continue;
            }
            let mut els = Vec::new();
            self.atom(atoms[i], &mut els);
            for mut el in els {
                // the operator font is upright
                if el.name == "mi"
                    && el.get("mathvariant").is_none()
                    && el.text.chars().count() == 1
                {
                    el.set("mathvariant", "normal");
                }
                kids.push(el);
            }
            i += 1;
        }
        match kids.len() {
            // MathJax reads the name as one identifier: its characters of one argument together
            _ if kids.len() > 1
                && kids.iter().all(|k| k.is_token() && k.name != "mtext")
                && same_argument =>
            {
                let text: String = kids.iter().map(|k| k.text.as_str()).collect();
                El::token("mi", text).attr("data-mjx-texclass", "OP")
            }
            1 if kids[0].name == "mi" => {
                let mut el = kids.pop().expect("one identifier");
                el.attrs.retain(|(n, _)| *n != "data-mjx-auto-op");
                el.set("data-mjx-texclass", "OP");
                el
            }
            _ => El::class_row("OP", kids),
        }
    }

    /// `\not` over its argument, or `\ne`.
    fn negation(&self, a: AtomId, equals: bool) -> Vec<El> {
        if equals {
            return vec![El::token("mo", "\u{2260}")];
        }
        let inner: Vec<AtomId> = self
            .ad
            .visible(self.body(a))
            .into_iter()
            .filter(|&x| !self.tree.is(x, AtomType::Overlap))
            .collect();
        let mut els = Vec::new();
        for x in inner {
            self.atom(x, &mut els);
        }
        // MathJax's \not: the slash over the next token (its negated character, else U+0338), or a slash alone
        match els.first_mut().and_then(first_token) {
            Some(token) => token.text = tables::negated(&token.text),
            None => els.insert(
                0,
                El::class_row(
                    "REL",
                    vec![El::new("mpadded")
                        .attr("width", "0")
                        .with(vec![El::token("mtext", "\u{29f8}")])],
                ),
            ),
        }
        els
    }

    /// `\overset`, `\underset`, `\overunderset`, `\stackrel`.
    fn stack(&self, a: AtomId, stack: Stack) -> El {
        let base = self.row(self.body(a));
        let above = || self.row(self.branch(a, BranchName::Above));
        let below = || self.row(self.branch(a, BranchName::Below));
        match stack {
            Stack::Over => El::new("mover").with(vec![base, above()]),
            Stack::Under => El::new("munder").with(vec![base, below()]),
            Stack::Both => El::new("munderover").with(vec![base, below(), above()]),
            Stack::Class(class) => {
                let base = El::class_row("OP", vec![base]);
                let has_below = self.ad.non_empty(self.branch(a, BranchName::Below));
                let inner = if has_below {
                    El::new("munderover").with(vec![base, below(), above()])
                } else {
                    El::new("mover").with(vec![base, above()])
                };
                El::class_row(class_name_of(class), vec![inner])
            }
        }
    }

    /// `\overbrace`, `\overrightarrow` ...: the body with a stretchy symbol over or under it.
    fn over_arrow(&self, a: AtomId, under: bool, picture: OverPicture) -> El {
        let body = self.row(self.body(a));
        let name = if under { "munder" } else { "mover" };
        match picture {
            OverPicture::Brace => {
                let mark = El::token("mo", if under { "\u{23df}" } else { "\u{23de}" });
                El::class_row("OP", vec![El::new(name).with(vec![body, mark])])
            }
            OverPicture::Arrow(fill) => El::new(name).with(vec![
                body,
                El::token("mo", tables::fill_char(&fill).to_string()),
            ]),
            OverPicture::None => body,
        }
    }

    /// `\xrightarrow[below]{above}`
    fn extensible_arrow(&self, a: AtomId, arrows: ExtArrows) -> El {
        let ch = match arrows {
            ExtArrows::One(arrow) => tables::fill_char(&arrow.fill),
            ExtArrows::Pair(upper, lower) => tables::pair_char(&upper.fill, &lower.fill),
        };
        let arrow =
            El::new("mstyle").attr("scriptlevel", "0").with(vec![
                El::token("mo", ch.to_string()).attr("data-mjx-texclass", "REL")
            ]);
        let label = |name: BranchName| {
            let b = self
                .branch(a, name)
                .filter(|b| self.ad.non_empty(Some(b)))?;
            Some(El::new("mpadded").with(vec![self.row(Some(b))]))
        };
        // the label above is the mandatory argument: there even when empty
        let above = label(BranchName::Above)
            .or_else(|| Some(El::new("mpadded").with(vec![El::new("mrow")])));
        match (label(BranchName::Below), above) {
            (Some(b), Some(p)) => El::new("munderover").with(vec![arrow, b, p]),
            (Some(b), None) => El::new("munder").with(vec![arrow, b]),
            (None, Some(p)) => El::new("mover").with(vec![arrow, p]),
            (None, None) => arrow,
        }
    }

    /// latex.ltx `\rule[raise]{width}{height}`.
    fn rule(&self, a: AtomId) -> El {
        let args = self.tree.atom(a).args.clone().unwrap_or_default();
        let value = |i: usize| match args.get(i) {
            Some(Some(crate::parse::Argument::Value(v))) => Some(super::value_text(v)),
            _ => None,
        };
        let mut space = El::new("mspace");
        if let Some(w) = value(1) {
            space.set("width", w);
        }
        if let Some(h) = value(2) {
            space.set("height", h);
        }
        space.set("mathbackground", "black");
        match value(0) {
            Some(raise) => {
                let (up, down) = match raise.strip_prefix('-') {
                    Some(r) => (format!("-{r}"), format!("+{r}")),
                    None => (format!("+{raise}"), format!("-{raise}")),
                };
                El::new("mpadded")
                    .attr("voffset", raise)
                    .attr("height", up)
                    .attr("depth", down)
                    .with(vec![space])
            }
            None => space,
        }
    }

    /// A tag's text, in parentheses unless starred.
    pub fn tag_text(&self, a: AtomId, parens: bool) -> String {
        let text: String = self
            .ad
            .visible(self.body(a))
            .iter()
            .filter_map(|&x| self.ad.value(x))
            .collect();
        if parens {
            format!("({text})")
        } else {
            text
        }
    }

    /// mhchem's arrow (`->`, `<=>` ...), with its labels.
    fn chem_arrow(&self, a: AtomId) -> El {
        let name = match self.tree.atom(a).args.as_ref().and_then(|x| x.first()) {
            Some(Some(crate::parse::Argument::String(s))) => s.as_str(),
            _ => "yields",
        };
        let label = |n: BranchName| {
            let b = self.branch(a, n).filter(|b| self.ad.non_empty(Some(b)))?;
            Some(El::new("mpadded").with(vec![self.row(Some(b))]))
        };
        let (below, above) = (label(BranchName::Below), label(BranchName::Above));
        let (long, short) = match name {
            "yieldsLeft" => ('\u{27f5}', '\u{2190}'),
            "mesomerism" => ('\u{27f7}', '\u{2194}'),
            "yieldsLeftRight" => ('\u{21c4}', '\u{21c4}'),
            n if n.starts_with("equilibrium") => ('\u{21cc}', '\u{21cc}'),
            _ => ('\u{27f6}', '\u{2192}'),
        };
        if below.is_none() && above.is_none() {
            return El::class_row(
                "REL",
                vec![El::token("mo", long.to_string()).attr("stretchy", "false")],
            );
        }
        let arrow = El::new("mstyle")
            .attr("scriptlevel", "0")
            .with(vec![
                El::token("mo", short.to_string()).attr("data-mjx-texclass", "REL")
            ]);
        let inner = match (below, above) {
            (Some(b), Some(p)) => El::new("munderover").with(vec![arrow, b, p]),
            (Some(b), None) => El::new("munder").with(vec![arrow, b]),
            (None, Some(p)) => El::new("mover").with(vec![arrow, p]),
            (None, None) => arrow,
        };
        El::class_row("REL", vec![inner])
    }

    /// tensor.sty's `\tensor{T}{^a_b}` and `\indices`: the scripts after the base, staggered.
    fn tensor(&self, a: AtomId) -> Vec<El> {
        let mut out = self.list(self.body(a));
        let scripts = self.ad.visible(self.branch(a, BranchName::Below));
        for s in scripts {
            let base = match out.last() {
                Some(_) if !out.is_empty() => El::class_row("ORD", Vec::new()),
                _ => El::token("mi", ""),
            };
            out.push(self.scripted(s, base));
        }
        out
    }

    /// amsmath's `\pmod`, `\pod`, `\mod`.
    fn modulo(&self, a: AtomId, parens: bool, word: bool) -> Vec<El> {
        let arg = self
            .ad
            .visible(self.body(a))
            .into_iter()
            .find(|&x| self.tree.is(x, AtomType::MacroArgument));
        let inner = self.list(arg.and_then(|x| self.body(x)));
        let space = |w: &str| El::new("mspace").attr("width", w);
        let mut out = Vec::new();
        if parens {
            out.push(
                El::new("mstyle")
                    .attr("scriptlevel", "0")
                    .with(vec![space("1em")]),
            );
            out.push(class_token("(", Class::Open));
            if word {
                out.push(El::token("mi", "mod"));
                out.push(space("0.333em"));
            }
            out.extend(inner);
            out.push(class_token(")", Class::Close));
        } else {
            // amsmath's \mod: 18mu in display style, 12mu in text style
            out.push(space(if self.display { "1em" } else { "0.667em" }));
            out.push(El::token("mi", "mod"));
            let thin = El::new("mstyle")
                .attr("scriptlevel", "0")
                .with(vec![space("0.167em")]);
            out.push(thin.clone());
            out.push(thin);
            out.extend(inner);
        }
        out
    }

    /// amsmath's `\sideset{_a^b}{_c^d}\sum`: the left scripts on an empty base, then the operator with the right
    /// ones.
    fn sideset(&self, a: AtomId) -> Vec<El> {
        let args: Vec<AtomId> = self
            .ad
            .visible(self.body(a))
            .into_iter()
            .filter(|&x| self.tree.is(x, AtomType::MacroArgument))
            .collect();
        let [left, right, op] = args[..] else {
            return self.list(self.body(a));
        };
        let mut out = Vec::new();
        for s in self.ad.visible(self.body(left)) {
            out.push(self.scripted(s, El::class_row("ORD", Vec::new())));
        }
        let mut base = self.list(self.body(op));
        for s in self.ad.visible(self.body(right)) {
            let b = base.pop().unwrap_or_else(|| El::token("mi", ""));
            base.push(El {
                attrs: b.attrs.clone(),
                ..self.scripted(s, El { ..b })
            });
        }
        out.extend(base);
        out
    }

    /// amsmath's dots: `\dots` chooses by what follows it, as the layout does.
    fn dots(&self, a: AtomId, dots: Dots, ch: Option<char>) -> El {
        let centered = match dots {
            Dots::Auto => {
                let next = self.ad.next_token(a);
                let class = crate::commands::symbol_named(&next).map(|s| s.class);
                matches!(class, Some(Class::Bin | Class::Rel))
                    || matches!(
                        crate::layout::kind_of_name(&next),
                        Some(Structure::Negation { equals: false })
                    )
            }
            Dots::Centered | Dots::Integrals => true,
            Dots::Commas | Dots::Other => false,
        };
        let text = match (dots, ch) {
            (Dots::Auto, _) | (_, None) => {
                if centered {
                    '\u{22ef}'
                } else {
                    '\u{2026}'
                }
            }
            (_, Some(c)) => c,
        };
        El::token("mo", text.to_string())
    }

    /// The function application after a function name (`\sin x`), as MathJax adds it: not before a space, a
    /// binary operator, a relation, a closing fence or punctuation, nor at the end of a list.
    pub fn applies(&self, a: AtomId, next: Option<AtomId>) -> Option<El> {
        let function = match self.kind_of(a) {
            Some(Structure::Operator {
                limits,
                function: true,
                ..
            }) if !self.recorded_ordinary(a) => !self
                .limits_recorded(a)
                .unwrap_or(limits != EntryLimits::Adjacent),
            Some(Structure::Operator { .. }) => false,
            // MathJax applies `\mathop{..}` as a function too
            Some(Structure::MathOperator) => true,
            _ => false,
        };
        if !function {
            return None;
        }
        let next = next?;
        let blocked = match self.tree.type_of(next) {
            Some(AtomType::Spacing | AtomType::Space) => true,
            Some(AtomType::Mbin | AtomType::Mrel | AtomType::Mclose | AtomType::Mpunct) => true,
            Some(AtomType::Subsup | AtomType::First) | None => true,
            _ => matches!(self.kind_of(next), Some(Structure::Space(_))),
        };
        (!blocked).then(apply_function)
    }
}

/// The first token of an element (a scripted token's base, an ordinary group's token).
fn first_token(el: &mut El) -> Option<&mut El> {
    if el.is_token() {
        return Some(el);
    }
    match el.name {
        "mrow" | "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" => {
            el.kids.first_mut().and_then(first_token)
        }
        _ => None,
    }
}

/// A class written as a word (`\stackrel`'s `mrel`).
fn class_name_of(class: &str) -> &'static str {
    match class {
        "mbin" | "bin" => "BIN",
        "mop" | "op" => "OP",
        "mord" | "ord" => "ORD",
        _ => "REL",
    }
}

/// The pieces of an arrow fill, for `tables::fill_char`.
pub fn piece_name(piece: &FillPiece) -> Option<&'static str> {
    match piece {
        FillPiece::One(name) => Some(name),
        FillPiece::Group(pieces) => pieces.iter().find_map(piece_name),
        FillPiece::Bar { .. } => None,
    }
}
