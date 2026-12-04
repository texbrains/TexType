//! LaTeX -> Presentation MathML for Word and MathType equations, from the same atoms the pictures are laid out from
//! (docs/MATHML.md). The writer walks the tree as the layout does: by atom type, and by the structure kind of an
//! atom's table entry (never by a command's name); each kind is written once.
//!
//! Contract: the MathML has the shapes `core/convert`'s OMML and MathType writers were built on, MathJax's: tokens
//! as MathJax makes them (`tokens`), groups as `mrow` with `data-mjx-texclass`, a function name followed by U+2061,
//! fences as `mo` with `stretchy`/`fence`/`symmetric`, styles as `mathvariant`, colours as `mstyle mathcolor`,
//! spaces as `mspace` widths, and each big operator's operand in one `mrow` (`operands`). Only what those writers
//! read is written (docs/MATHML.md, section 3).
//!
//! - `tokens`: symbols, letters, digits, text;
//! - `atoms`: one function per atom type the layout handles (scripts, fractions, radicals, fences, accents, boxes,
//!   arrays);
//! - `kinds`: one exhaustive match over the structure kinds and the rows kinds of environments;
//! - `operands`: the big operators' operands.

mod arrays;
mod atoms;
mod kinds;
mod operands;
mod tables;
mod tokens;

use crate::layout::Adapter;
use crate::parse::{AtomId, AtomType, BranchName, ParseMode, Tree};
use crate::render::{with_layout, EngineSvgOptions};

/// LaTeX as MathML: read and checked exactly as `render::layout_formula` reads it (the same parse, the same custom
/// symbols, the same errors: a formula the engine cannot draw is an error, one it draws is an equation).
pub fn latex_to_mathml(latex: &str, opts: &EngineSvgOptions) -> Result<String, String> {
    with_layout(latex, opts, |laid| {
        let w = Writer {
            tree: laid.tree,
            ad: laid.adapter,
            display: opts.display_mode,
        };
        let atoms: Vec<AtomId> = laid
            .tree
            .branch(laid.tree.root, BranchName::Body)
            .cloned()
            .unwrap_or_default();
        let mut root = El::new("math").attr("xmlns", "http://www.w3.org/1998/Math/MathML");
        if opts.display_mode {
            root = root.attr("display", "block");
        }
        root.kids = w.formula(&atoms);
        movable_limits(&mut root, opts.display_mode);
        operands::group(&mut root);
        let mut out = String::new();
        root.write(&mut out);
        Ok(out)
    })
}

/// A MathML element.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct El {
    pub name: &'static str,
    pub attrs: Vec<(&'static str, String)>,
    pub text: String,
    pub kids: Vec<El>,
    /// limits under and over an operator that is no `mo` (`\mathop`, `\operatorname*`), not set by `\limits`:
    /// they move beside it outside display style (not written)
    pub movable: bool,
}

impl El {
    pub fn new(name: &'static str) -> El {
        El {
            name,
            ..El::default()
        }
    }
    /// A token element with its text.
    pub fn token(name: &'static str, text: impl Into<String>) -> El {
        El {
            name,
            text: text.into(),
            ..El::default()
        }
    }
    pub fn attr(mut self, name: &'static str, value: impl Into<String>) -> El {
        self.set(name, value);
        self
    }
    pub fn set(&mut self, name: &'static str, value: impl Into<String>) {
        let value = value.into();
        match self.attrs.iter_mut().find(|(n, _)| *n == name) {
            Some(a) => a.1 = value,
            None => self.attrs.push((name, value)),
        }
    }
    pub fn get(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
    }
    pub fn with(mut self, kids: Vec<El>) -> El {
        self.kids = kids;
        self
    }
    /// An `mrow` of a TeX class (`ORD`, `OP` ...).
    pub fn class_row(class: &str, kids: Vec<El>) -> El {
        El::new("mrow").attr("data-mjx-texclass", class).with(kids)
    }
    /// One element for several: the element itself when it is one, else an inferred row.
    pub fn one(mut kids: Vec<El>) -> El {
        if kids.len() == 1 {
            kids.pop().unwrap()
        } else {
            El::new("mrow").with(kids)
        }
    }
    pub fn is_token(&self) -> bool {
        matches!(self.name, "mi" | "mo" | "mn" | "mtext" | "ms")
    }

    fn write(&self, out: &mut String) {
        out.push('<');
        out.push_str(self.name);
        for (name, value) in &self.attrs {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            escape(value, out);
            out.push('"');
        }
        out.push('>');
        escape(&self.text, out);
        for kid in &self.kids {
            kid.write(out);
        }
        out.push_str("</");
        out.push_str(self.name);
        out.push('>');
    }
}

fn escape(text: &str, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

/// MathJax's movable limits of an operator that is no `mo`: outside display style its scripts go beside it.
/// `display` is the display style the element inherits, as MathJax passes it down.
fn movable_limits(el: &mut El, display: bool) {
    let display = match el.get("displaystyle") {
        Some(v) => v == "true",
        None => display,
    };
    if el.movable && !display {
        el.name = match el.name {
            "munder" => "msub",
            "mover" => "msup",
            "munderover" => "msubsup",
            name => name,
        };
    }
    let name = el.name;
    let table = el.get("displaystyle") == Some("true");
    for (i, kid) in el.kids.iter_mut().enumerate() {
        // a fraction's parts, scripts and a root's index are in text style or smaller
        let inherited = match name {
            "mfrac" => false,
            "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" | "mroot" => {
                display && i == 0
            }
            // a table's cells are in text style unless it says otherwise
            "mtable" => table,
            _ => display,
        };
        movable_limits(kid, inherited);
    }
}

/// The writer of one formula.
pub(crate) struct Writer<'a> {
    pub tree: &'a Tree,
    pub ad: &'a Adapter<'a>,
    pub display: bool,
}

impl<'a> Writer<'a> {
    /// The whole formula; a display's own `\tag` becomes a labelled row, as MathJax writes it.
    fn formula(&self, atoms: &[AtomId]) -> Vec<El> {
        let tag = atoms.iter().copied().find(|&a| {
            matches!(
                self.kind_of(a),
                Some(crate::commands::Structure::Tag { .. } | crate::commands::Structure::NoTag)
            )
        });
        let (Some(tag), true) = (tag, self.display) else {
            return self.list(Some(atoms));
        };
        let rest: Vec<AtomId> = atoms.iter().copied().filter(|&a| a != tag).collect();
        let label = match self.kind_of(tag) {
            Some(crate::commands::Structure::Tag { parens }) => {
                vec![El::token("mtext", self.tag_text(tag, parens))]
            }
            _ => vec![El::new("mrow")],
        };
        let row = El::new("mlabeledtr").with(vec![
            El::new("mtd").with(label),
            El::new("mtd").with(self.list(Some(&rest))),
        ]);
        vec![El::new("mtable")
            .attr("displaystyle", "true")
            .with(vec![row])]
    }

    /// A list of atoms (a branch's contents): style runs (colours, alphabets, text) and their atoms.
    pub fn list(&self, atoms: Option<&[AtomId]>) -> Vec<El> {
        let visible = self.inline_bodies(self.ad.visible(atoms));
        let mut out = Vec::new();
        let mut i = 0;
        while i < visible.len() {
            let a = visible[i];
            // a background its parent does not have (\colorbox): MathJax's padded box of that colour
            if let Some(bg) = self.own_background(a) {
                let j = self.run_end(&visible, i, |b| self.background_of(b) == Some(bg));
                let mut inner = Vec::new();
                self.coloured(&visible[i..j], &mut inner);
                out.push(
                    El::new("mpadded")
                        .attr("mathbackground", bg)
                        .attr("width", "+10px")
                        .attr("height", "+5px")
                        .attr("depth", "+5px")
                        .attr("lspace", "5px")
                        .with(inner),
                );
                i = j;
                continue;
            }
            let mut j = i + 1;
            while j < visible.len() && self.own_background(visible[j]).is_none() {
                j += 1;
            }
            self.coloured(&visible[i..j], &mut out);
            i = j;
        }
        out
    }

    /// Where the run starting at `i` ends: the atoms meeting `same`, read in one argument (`\textcolor{c}{..}`
    /// twice is two groups).
    fn run_end(&self, atoms: &[AtomId], i: usize, same: impl Fn(AtomId) -> bool) -> usize {
        let argument = self.argument(atoms[i]);
        let mut j = i + 1;
        while j < atoms.len() && same(atoms[j]) && self.argument(atoms[j]) == argument {
            j += 1;
        }
        j
    }

    /// Atoms of one background: colour runs as `mstyle`.
    fn coloured(&self, atoms: &[AtomId], out: &mut Vec<El>) {
        let mut i = 0;
        while i < atoms.len() {
            let a = atoms[i];
            if let Some(color) = self.own_color(a) {
                let j = self.run_end(atoms, i, |b| self.color_of(b) == Some(color));
                let mut inner = Vec::new();
                self.runs(&atoms[i..j], &mut inner);
                out.push(El::new("mstyle").attr("mathcolor", color).with(inner));
                i = j;
                continue;
            }
            let mut j = i + 1;
            while j < atoms.len() && self.own_color(atoms[j]).is_none() {
                j += 1;
            }
            self.runs(&atoms[i..j], out);
            i = j;
        }
    }

    fn background_of(&self, a: AtomId) -> Option<&'a str> {
        let st = &self.tree.atom(a).style;
        st.str("verbatimBackgroundColor")
            .or_else(|| st.str("backgroundColor"))
            .filter(|c| !c.is_empty() && *c != "none")
    }

    /// The background an atom is written with, when its list parent has another.
    fn own_background(&self, a: AtomId) -> Option<&'a str> {
        let bg = self.background_of(a)?;
        let parent = self.ad.list_parent(a).and_then(|p| self.background_of(p));
        (parent != Some(bg)).then_some(bg)
    }

    /// The atoms with each inline definition replaced by its body, as the layout reads them; an entry with a
    /// MathML of its own stays.
    fn inline_bodies(&self, atoms: Vec<AtomId>) -> Vec<AtomId> {
        let mut out = Vec::with_capacity(atoms.len());
        for a in atoms {
            let own = self.ad.entry(a).is_some_and(|e| e.mathml.is_some());
            if self.ad.is_inline(a) && !self.ad.has_scripts(a) && !own {
                out.extend(self.inline_bodies(self.ad.visible(self.body(a))));
            } else {
                out.push(a);
            }
        }
        out
    }

    /// The colour an atom is written with (as the user wrote it), when its list parent has another.
    fn own_color(&self, a: AtomId) -> Option<&'a str> {
        let color = self.color_of(a)?;
        let parent = self.ad.list_parent(a).and_then(|p| self.color_of(p));
        (parent != Some(color)).then_some(color)
    }

    fn color_of(&self, a: AtomId) -> Option<&'a str> {
        let st = &self.tree.atom(a).style;
        st.str("verbatimColor")
            .or_else(|| st.str("color"))
            .filter(|c| !c.is_empty())
    }

    /// Atoms of one colour: alphabet runs become one group, text runs one `mtext`, digits one `mn`.
    fn runs(&self, atoms: &[AtomId], out: &mut Vec<El>) {
        let mut i = 0;
        while i < atoms.len() {
            let a = atoms[i];
            if self.is_text(a) {
                let mut j = i;
                while j < atoms.len()
                    && self.ad.mode(atoms[j]) == ParseMode::Text
                    && !self.tree.is(atoms[j], AtomType::Array)
                    && self.text_key(atoms[j]) == self.text_key(a)
                    && self.argument(atoms[j]) == self.argument(a)
                {
                    j += 1;
                }
                if j > i {
                    out.extend(self.text_run(&atoms[i..j]));
                    i = j;
                    continue;
                }
            }
            if let Some(alphabet) = self.alphabet_run_key(a) {
                let mut j = i + 1;
                while j < atoms.len()
                    && self.alphabet_run_key(atoms[j]).as_deref() == Some(alphabet.as_str())
                    && self.argument(atoms[j]) == self.argument(a)
                {
                    j += 1;
                }
                let mut inner = Vec::new();
                self.atoms_into(&atoms[i..j], &mut inner, true, atoms.get(j).copied());
                out.push(El::class_row("ORD", inner));
                i = j;
                continue;
            }
            let mut j = i + 1;
            while j < atoms.len()
                && self.alphabet_run_key(atoms[j]).is_none()
                && !self.is_text(atoms[j])
            {
                j += 1;
            }
            self.atoms_into(&atoms[i..j], out, false, atoms.get(j).copied());
            i = j;
        }
    }

    /// Atoms in a row: digits joined into numbers, letters of an alphabet into one identifier, each atom with its
    /// scripts.
    fn atoms_into(
        &self,
        atoms: &[AtomId],
        out: &mut Vec<El>,
        alphabet: bool,
        after: Option<AtomId>,
    ) {
        let mut i = 0;
        while i < atoms.len() {
            if let Some((el, n)) = self.number(&atoms[i..]) {
                out.push(el);
                i += n;
                continue;
            }
            if alphabet {
                if let Some((el, n)) = self.word(&atoms[i..]) {
                    out.push(el);
                    i += n;
                    continue;
                }
            }
            self.atom(atoms[i], out);
            out.extend(self.applies(atoms[i], atoms.get(i + 1).copied().or(after)));
            i += 1;
        }
    }

    /// One atom, appended to `out` with its scripts; a script atom attaches to what is before it.
    pub fn atom(&self, a: AtomId, out: &mut Vec<El>) {
        if self.tree.is(a, AtomType::Subsup) {
            let base = out.pop().unwrap_or_else(|| El::token("mi", ""));
            out.push(self.scripted(a, base));
            return;
        }
        let mut items = self.atom_body(a);
        if self.ad.has_scripts(a) {
            let base = match items.len() {
                0 => El::token("mi", ""),
                1 => items.pop().unwrap(),
                _ => El::class_row("ORD", std::mem::take(&mut items)),
            };
            items.push(self.scripted(a, base));
        }
        out.extend(items);
    }

    /// A branch as one element (a script, a fraction's part): MathJax's braced argument.
    pub fn arg(&self, atoms: Option<&[AtomId]>) -> El {
        let kids = self.list(atoms);
        match kids.len() {
            1 => kids.into_iter().next().expect("one element"),
            _ => El::class_row("ORD", kids),
        }
    }

    /// A branch as an inferred row (a radicand, a cell).
    pub fn row(&self, atoms: Option<&[AtomId]>) -> El {
        El::one(self.list(atoms))
    }

    /// A text atom (a space command is written as one of its own).
    fn is_text(&self, a: AtomId) -> bool {
        self.ad.mode(a) == ParseMode::Text && !self.tree.is(a, AtomType::Space)
    }

    /// The style or mode command's argument an atom was read in (`Tree::arguments`).
    pub fn argument(&self, a: AtomId) -> Option<u32> {
        self.tree.arguments.get(&a).copied()
    }

    pub fn body(&self, a: AtomId) -> Option<&'a [AtomId]> {
        self.ad.body(a)
    }

    pub fn branch(&self, a: AtomId, name: BranchName) -> Option<&'a [AtomId]> {
        self.ad.branch(a, name).map(Vec::as_slice)
    }
}

/// A LaTeX value as written (a colour's name, a dimension).
pub(crate) fn value_text(value: &crate::parse::types::LatexValue) -> String {
    match &value.kind {
        crate::parse::types::ValueKind::String(s) => s.clone(),
        _ => crate::parse::registers::serialize_latex_value(Some(value)).unwrap_or_default(),
    }
}
