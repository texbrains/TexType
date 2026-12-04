//! One function per atom type the layout handles: scripts, groups, fractions, radicals, fences, accents, operators,
//! spaces, phantoms, boxes, overlaps. Constructs identified by their entry's kind go to `kinds`.

use super::{tables, tokens, El, Writer};
use crate::commands::kinds::{Fraction, Limits as EntryLimits};
use crate::commands::{Class, Structure};
use crate::parse::atom::AtomKind;
use crate::parse::types::Limits;
use crate::parse::{AtomId, AtomType, BranchName};

/// MathJax's sizes of `\big` ... `\Bigg`, in em.
const DELIMITER_SIZES: [&str; 4] = ["1.2em", "1.623em", "2.047em", "2.470em"];

/// MathJax's `\bbox` padding: the same space on every side.
fn padded(padding: &str, inner: El) -> El {
    let number_end = padding
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(padding.len());
    let (number, unit) = padding.split_at(number_end);
    let width = number
        .parse::<f64>()
        .map_or(padding.to_string(), |n| format!("{}{unit}", 2.0 * n));
    El::new("mpadded")
        .attr("height", format!("+{padding}"))
        .attr("depth", format!("+{padding}"))
        .attr("lspace", padding)
        .attr("width", format!("+{width}"))
        .with(vec![inner])
}

/// The application of a function to what follows it (U+2061).
pub fn apply_function() -> El {
    El::token("mo", "\u{2061}").attr("data-mjx-texclass", "NONE")
}

impl<'a> Writer<'a> {
    /// What an atom writes, without its own scripts.
    pub fn atom_body(&self, a: AtomId) -> Vec<El> {
        if let Some(els) = self.kind_atom(a) {
            return els;
        }
        let at = self.tree.atom(a);
        match at.type_ {
            Some(AtomType::First) => Vec::new(),
            Some(AtomType::Space) => vec![El::token("mtext", "\u{a0}")],
            Some(AtomType::Macro) => self.list(self.body(a)),
            Some(AtomType::MacroArgument) => self.list(self.body(a)),
            Some(AtomType::Group) => vec![El::class_row("ORD", self.list(self.body(a)))],
            Some(AtomType::Genfrac) => vec![self.fraction(a)],
            Some(AtomType::Surd) => vec![self.radical(a)],
            Some(AtomType::Accent) => vec![self.accent(a)],
            Some(AtomType::LeftRight) => vec![self.left_right(a)],
            Some(AtomType::Delim) => self.middle(a),
            Some(AtomType::SizedDelim) => vec![self.sized_delimiter(a)],
            Some(AtomType::ExtensibleSymbol | AtomType::Operator) => vec![self.operator(a)],
            Some(AtomType::Error) => self.recorded(a),
            Some(AtomType::Spacing) => self.spacing(a),
            Some(AtomType::Placeholder) => vec![El::token("mi", "")],
            Some(AtomType::Phantom) => vec![self.phantom(a)],
            Some(AtomType::Box) => vec![self.boxed(a)],
            Some(AtomType::Enclose) => vec![self.enclose(a)],
            Some(AtomType::Overlap) => vec![self.overlap(a)],
            Some(AtomType::Array) => vec![self.array(a)],
            Some(
                AtomType::Mord
                | AtomType::Mbin
                | AtomType::Mrel
                | AtomType::Mopen
                | AtomType::Mclose
                | AtomType::Mpunct
                | AtomType::Minner
                | AtomType::Mop,
            ) => match self.body(a) {
                Some(_) if at.value.is_none() => self.list(self.body(a)),
                _ => vec![self.symbol(a)],
            },
            Some(AtomType::Text) => self.text_run(&[a]),
            Some(AtomType::Composition) => Vec::new(),
            _ => match self.body(a) {
                Some(_) => self.list(self.body(a)),
                None if at.value.is_some() => vec![self.symbol(a)],
                None => Vec::new(),
            },
        }
    }

    /// A base with the atom's scripts: beside it, or under and over it (an operator with limits, `\limits`).
    pub fn scripted(&self, a: AtomId, base: El) -> El {
        let sub = self
            .branch(a, BranchName::Subscript)
            .map(|b| self.arg(Some(b)));
        let sup = self
            .branch(a, BranchName::Superscript)
            .map(|b| self.arg(Some(b)));
        let at = self.tree.atom(a);
        let sup = sup.map(merge_primes);
        let primes = sup.as_ref().is_some_and(|p| {
            p.name == "mo"
                && p.text
                    .chars()
                    .all(|c| ('\u{2032}'..='\u{2034}').contains(&c) || c == '\u{2057}')
        });
        let movable = base.get("movablelimits") == Some("true");
        let limits = !primes
            && match at.subsup_placement {
                _ if at.type_ == Some(AtomType::Subsup) => movable,
                Some(Limits::Adjacent) if !at.explicit_subsup_placement && movable => true,
                // an arrow with labels takes its own scripts beside it
                Some(Limits::OverUnder) => {
                    !matches!(self.kind_of(a), Some(Structure::ExtensibleArrow(_)))
                }
                Some(Limits::Auto) => matches!(
                    at.type_,
                    Some(AtomType::ExtensibleSymbol | AtomType::Operator | AtomType::Overunder)
                ),
                _ => false,
            };
        let names = if limits {
            ["munder", "mover", "munderover"]
        } else {
            ["msub", "msup", "msubsup"]
        };
        // an operator that is no `mo` keeps its limits only in display style, unless `\limits` says so
        let movable = limits
            && !at.explicit_subsup_placement
            && matches!(
                self.kind_of(a),
                Some(Structure::MathOperator | Structure::OperatorName { .. })
            );
        let mut el = match (sub, sup) {
            (Some(b), None) => El::new(names[0]).with(vec![base, b]),
            (None, Some(p)) => El::new(names[1]).with(vec![base, p]),
            (Some(b), Some(p)) => El::new(names[2]).with(vec![base, b, p]),
            (None, None) => return base,
        };
        el.movable = movable;
        el
    }

    /// `\frac`, `\binom`, `\genfrac`, `a \over b` ...
    fn fraction(&self, a: AtomId) -> El {
        let AtomKind::Genfrac(g) = &self.tree.atom(a).kind else {
            unreachable!("a genfrac atom holds its data")
        };
        let continued = matches!(
            self.kind_of(a),
            Some(Structure::Fraction(Fraction::Continued))
        );
        let part = |name: BranchName| {
            let atoms = self.branch(a, name);
            if !continued {
                return self.row(atoms);
            }
            // amsmath's \cfrac: each part after a strut, in text style
            let strut = El::new("mpadded")
                .attr("height", "8.6pt")
                .attr("depth", "3pt")
                .attr("width", "0")
                .with(vec![El::new("mrow")]);
            let text = El::new("mstyle")
                .attr("displaystyle", "false")
                .attr("scriptlevel", "0")
                .with(vec![El::class_row("ORD", self.list(atoms))]);
            El::new("mrow").with(vec![strut, text])
        };
        let mut frac =
            El::new("mfrac").with(vec![part(BranchName::Above), part(BranchName::Below)]);
        if continued {
            let align = match g.align.as_str() {
                "l" => Some("left"),
                "r" => Some("right"),
                _ => None,
            };
            if let Some(align) = align {
                frac.set("numalign", align);
                frac.set("denomalign", align);
            }
        }
        if !g.has_bar_line {
            frac.set("linethickness", "0");
        } else if let Some(t) = &g.bar_thickness {
            frac.set("linethickness", super::value_text(t));
        }
        let delim = |d: &Option<String>, class: &str| {
            d.as_deref()
                .filter(|d| !d.is_empty() && *d != ".")
                .map(|d| {
                    let text: String = delimiter_text(d);
                    El::class_row(
                        class,
                        vec![El::token("mo", text)
                            .attr("minsize", DELIMITER_SIZES[0])
                            .attr("maxsize", DELIMITER_SIZES[0])],
                    )
                })
        };
        let left = delim(&g.left_delim, "OPEN");
        let right = delim(&g.right_delim, "CLOSE");
        let mut out = if left.is_some() || right.is_some() {
            let mut kids = Vec::new();
            kids.extend(left);
            kids.push(frac);
            kids.extend(right);
            El::class_row("ORD", kids)
        } else {
            frac
        };
        if continued {
            return out;
        }
        if let Some(style) = g.mathstyle_name.as_deref() {
            let (display, level) = match style {
                "displaystyle" => ("true", "0"),
                "textstyle" => ("false", "0"),
                "scriptstyle" => ("false", "1"),
                _ => ("false", "2"),
            };
            out = El::new("mstyle")
                .attr("displaystyle", display)
                .attr("scriptlevel", level)
                .with(vec![out]);
        }
        out
    }

    fn radical(&self, a: AtomId) -> El {
        let body = self.row(self.body(a));
        match self.branch(a, BranchName::Above) {
            Some(index) if self.ad.non_empty(Some(index)) => {
                El::new("mroot").with(vec![body, self.row(Some(index))])
            }
            _ => El::new("msqrt").with(vec![body]),
        }
    }

    fn accent(&self, a: AtomId) -> El {
        let AtomKind::Accent { accent, svg_accent } = &self.tree.atom(a).kind else {
            unreachable!("an accent atom holds its accent")
        };
        let mark = match (accent.and_then(char::from_u32), svg_accent.as_deref()) {
            (Some(ch), _) => {
                let (ch, fixed) = tables::accent(ch);
                let mo = El::token("mo", ch.to_string());
                if fixed {
                    mo.attr("stretchy", "false")
                } else {
                    mo
                }
            }
            (None, Some(svg)) => El::token("mo", wide_accent(svg).to_string()),
            (None, None) => El::token("mo", ""),
        };
        // the accent takes the math alphabet it is written in (`\mathbf{\hat x}`), as MathJax's font
        let mark = self.styled(a, mark);
        let body = self.row(self.body(a));
        El::class_row("ORD", vec![El::new("mover").with(vec![body, mark])])
    }

    /// `\left( ... \right)`
    fn left_right(&self, a: AtomId) -> El {
        let AtomKind::LeftRight {
            left_delim,
            right_delim,
            ..
        } = &self.tree.atom(a).kind
        else {
            unreachable!("a leftright atom holds its delimiters")
        };
        let fence = |d: &Option<String>, class: &'static str| {
            let text = d.as_deref().map(delimiter_text).unwrap_or_default();
            let mo = El::token("mo", text.clone()).attr("data-mjx-texclass", class);
            if text.is_empty() {
                mo.attr("fence", "true")
                    .attr("stretchy", "true")
                    .attr("symmetric", "true")
            } else {
                mo
            }
        };
        let mut kids = vec![fence(left_delim, "OPEN")];
        kids.extend(self.list(self.body(a)));
        kids.push(fence(right_delim, "CLOSE"));
        El::class_row("INNER", kids)
    }

    /// `\middle|`: MathJax closes and opens the fence round it.
    fn middle(&self, a: AtomId) -> Vec<El> {
        let text = self.ad.value(a).map(delimiter_text).unwrap_or_default();
        vec![
            El::class_row("CLOSE", Vec::new()),
            El::token("mo", text),
            El::class_row("OPEN", Vec::new()),
        ]
    }

    /// `\big(` ...
    fn sized_delimiter(&self, a: AtomId) -> El {
        let AtomKind::SizedDelim { delim_type, size } = &self.tree.atom(a).kind else {
            unreachable!("a sizeddelim atom holds its size")
        };
        let text = self.ad.value(a).map(delimiter_text).unwrap_or_default();
        let size = DELIMITER_SIZES[usize::from(size.clamp(&1, &4) - 1)];
        let class = match delim_type.as_str() {
            "mopen" => "OPEN",
            "mclose" => "CLOSE",
            "mrel" => "REL",
            "mbin" => "BIN",
            _ => "ORD",
        };
        El::class_row(
            class,
            vec![El::token("mo", text)
                .attr("minsize", size)
                .attr("maxsize", size)],
        )
    }

    /// A big operator or an operator name.
    fn operator(&self, a: AtomId) -> El {
        let at = self.tree.atom(a);
        let value = at.value.as_deref().unwrap_or("");
        match self.kind_of(a) {
            // an operator LaTeX records as one ordinary character (`\Re`): that symbol
            Some(Structure::Operator {
                text: Some(text), ..
            }) if self.recorded_ordinary(a) => tokens::token(text, Class::Ord),
            // an operator of one symbol that does not grow (`\smallint`)
            Some(Structure::Operator {
                text: Some(text), ..
            }) if text.chars().count() == 1 && !text.chars().all(char::is_alphabetic) => {
                El::token("mo", text).attr("largeop", "false")
            }
            Some(Structure::Operator { text, limits, .. }) => {
                let text = text.unwrap_or(value);
                if !self
                    .limits_recorded(a)
                    .unwrap_or(limits != EntryLimits::Adjacent)
                {
                    El::token("mi", text).attr("data-mjx-texclass", "OP")
                } else {
                    El::token("mo", text)
                        .attr("data-mjx-texclass", "OP")
                        .attr("movablelimits", "true")
                }
            }
            _ => {
                let text: String = value.chars().map(tables::word_char).collect();
                let mut mo = El::token("mo", text).attr("data-mjx-texclass", "OP");
                if at.explicit_subsup_placement && at.subsup_placement == Some(Limits::Adjacent) {
                    mo.set("movablelimits", "false");
                }
                self.styled(a, mo)
            }
        }
    }

    /// Whether LaTeX's recorded list of an operator puts its scripts under and over it in display style (a
    /// `\mathop` without `\nolimits`); None without a recording.
    pub fn limits_recorded(&self, a: AtomId) -> Option<bool> {
        let items = self.ad.template(&self.tree.atom(a).command, None)?;
        items.iter().rev().find_map(|item| match item {
            crate::noads::MItem::Noad(n) if n.kind == crate::noads::OP_NOAD => {
                Some(n.subtype != crate::noads::NO_LIMITS)
            }
            _ => None,
        })
    }

    /// Whether LaTeX's recorded list of a command is one ordinary character.
    pub fn recorded_ordinary(&self, a: AtomId) -> bool {
        let at = self.tree.atom(a);
        self.ad
            .template(&at.command, None)
            .is_some_and(|items| {
                items.len() == 1
                    && matches!(&items[0], crate::noads::MItem::Noad(n) if n.kind == crate::noads::ORD_NOAD)
            })
    }

    /// A command only the recorded data draws (`\idotsint`): its MathML from the table.
    fn recorded(&self, a: AtomId) -> Vec<El> {
        match self.ad.entry(a) {
            Some(entry) if self.ad.recorded(entry.names[0]) => self.override_of(a, entry),
            _ => match self.body(a) {
                Some(body) => vec![El::class_row("ORD", self.list(Some(body)))],
                None => vec![El::token("mi", self.ad.value(a).unwrap_or(""))],
            },
        }
    }

    fn spacing(&self, a: AtomId) -> Vec<El> {
        self.space_of(a).into_iter().collect()
    }

    fn phantom(&self, a: AtomId) -> El {
        let AtomKind::Phantom {
            is_invisible,
            smash_height,
            smash_depth,
            smash_width,
        } = self.tree.atom(a).kind
        else {
            unreachable!("a phantom atom holds its flags")
        };
        let mut inner = self.row(self.body(a));
        if is_invisible {
            inner = El::new("mphantom").with(vec![inner]);
        }
        if smash_height || smash_depth || smash_width {
            let mut padded = El::new("mpadded");
            if smash_height {
                padded.set("height", "0");
            }
            if smash_depth {
                padded.set("depth", "0");
            }
            if smash_width {
                padded.set("width", "0");
            }
            inner = padded.with(vec![inner]);
        }
        El::class_row("ORD", vec![inner])
    }

    /// `\boxed`, `\colorbox`, `\fcolorbox`, `\bbox`.
    fn boxed(&self, a: AtomId) -> El {
        let AtomKind::Box(b) = &self.tree.atom(a).kind else {
            unreachable!("a box atom holds its data")
        };
        let inner = self.row(self.body(a));
        // MathJax's \bbox: a frame only with a border, a background only with a colour
        let bbox = matches!(self.kind_of(a), Some(Structure::BBox));
        if bbox && b.border.is_none() && b.backgroundcolor.is_none() {
            return match &b.padding {
                Some(padding) => padded(&super::value_text(padding), inner),
                None => inner,
            };
        }
        if matches!(self.kind_of(a), Some(Structure::Boxed)) {
            // amsmath's \boxed{#1}: \fbox{$\displaystyle #1$}
            let display = El::new("mstyle")
                .attr("displaystyle", "true")
                .attr("scriptlevel", "0")
                .with(vec![El::class_row("ORD", self.list(self.body(a)))]);
            return El::new("menclose")
                .attr("notation", "box")
                .with(vec![El::class_row("ORD", vec![display])]);
        }
        match &b.backgroundcolor {
            Some(color) if b.framecolor.is_none() => El::new("mpadded")
                .attr("mathbackground", super::value_text(color))
                .with(vec![inner]),
            _ => El::new("menclose")
                .attr("notation", "box")
                .with(vec![inner]),
        }
    }

    /// `\cancel`, `\enclose` ...
    fn enclose(&self, a: AtomId) -> El {
        let AtomKind::Enclose(e) = &self.tree.atom(a).kind else {
            unreachable!("an enclose atom holds its notations")
        };
        let notation: Vec<&str> = e
            .notation
            .iter()
            .filter(|(_, on)| *on)
            .map(|(n, _)| n.as_str())
            .collect();
        El::new("menclose")
            .attr("notation", notation.join(" "))
            .with(vec![self.row(self.body(a))])
    }

    /// `\llap`, `\rlap`, `\clap`.
    fn overlap(&self, a: AtomId) -> El {
        let AtomKind::Overlap { align, .. } = &self.tree.atom(a).kind else {
            unreachable!("an overlap atom holds its alignment")
        };
        let mut padded = El::new("mpadded").attr("width", "0");
        match align.as_deref() {
            Some("left") => padded.set("lspace", "-1width"),
            Some("center") => padded.set("lspace", "-0.5width"),
            _ => {}
        }
        El::class_row("ORD", vec![padded.with(vec![self.row(self.body(a))])])
    }

    /// The structure kind of an atom's entry.
    pub fn kind_of(&self, a: AtomId) -> Option<Structure> {
        self.ad.kind_of(a)
    }
}

/// A delimiter's character as MathJax writes it (`\{` is `{`, `\langle` is U+27E8).
pub fn delimiter_text(d: &str) -> String {
    if d == "." || d.is_empty() {
        return String::new();
    }
    let ch = match crate::commands::symbol_named(d) {
        Some(s) => s.char,
        None => d.chars().next().filter(|_| d.chars().count() == 1),
    };
    match ch {
        Some('<') => "\u{27e8}".into(),
        Some('>') => "\u{27e9}".into(),
        Some(c) => tables::fence_char(c).to_string(),
        None => d.trim_start_matches('\\').to_string(),
    }
}

/// Primes in a row as one prime character (three primes are U+2034), as MathJax writes them.
fn merge_primes(el: El) -> El {
    let count = |c: char| match c {
        '\u{2032}' => Some(1),
        '\u{2033}' => Some(2),
        '\u{2034}' => Some(3),
        '\u{2057}' => Some(4),
        _ => None,
    };
    let all_primes = el.kids.iter().all(|k| {
        k.name == "mo" && !k.text.is_empty() && k.text.chars().all(|c| count(c).is_some())
    });
    if el.name != "mrow" || el.kids.len() < 2 || !all_primes {
        return el;
    }
    let n: usize = el
        .kids
        .iter()
        .flat_map(|k| k.text.chars())
        .filter_map(count)
        .sum();
    let text = match n {
        2 => "\u{2033}".to_string(),
        3 => "\u{2034}".to_string(),
        4 => "\u{2057}".to_string(),
        _ => "\u{2032}".repeat(n),
    };
    El::token("mo", text)
}

/// The character of a wide accent's picture.
fn wide_accent(svg: &str) -> char {
    if svg.starts_with("widehat") {
        '^'
    } else if svg.starts_with("widetilde") {
        '~'
    } else if svg.starts_with("widecheck") {
        'ˇ'
    } else {
        '\u{2015}'
    }
}

/// A token for a class (re-exported for `kinds`).
pub fn class_token(text: &str, class: Class) -> El {
    tokens::token(text, class)
}
