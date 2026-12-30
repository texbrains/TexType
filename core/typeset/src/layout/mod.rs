//! Formula atoms -> TeX noads with LaTeX semantics (the layout adapter), ported from ui/kernel/src/layout
//! (latex-adapter.ts and its adapter-*.ts modules).
//!
//! Every construct is translated the way LaTeX (with amsmath, amssymb, mathtools, mathrsfs, bm, xcolor) would build
//! it: math codes and \mathchardefs, TeX's group simplification (tex.web 1186), script attachment (tex.web 1176),
//! and the macro definitions of \frac, \genfrac, \sqrt, \text, \operatorname, \big, ... Constructs that LaTeX builds
//! as boxes are built as boxes by running the TeX engine on the inner formulas.
//!
//! Every node carries the id of the atom that produced it (`Tag`); a run of atoms sharing a wrapper (a \text run, a
//! colour group, a \colorbox) has a run tag of its own (`Adapter::run_tag`), so the region of no single atom spans
//! the run.
//!
//! `Engine` is what a font profile sets up once (fonts, families, math parameters); `Adapter` converts one formula.
//! The constructs live in the modules below, each an `impl Adapter` block.

pub mod align;
mod arrays;
mod arrays_rules;
mod arrows;
mod atoms;
mod boxes;
mod displays;
mod engine;
mod math;
mod math_ops;
mod packages;
pub mod symbols;
mod table_rules;
pub mod tables;
pub mod text;
mod unicode_math;

pub use engine::{Engine, EngineOptions};

use crate::commands::{self, kinds::Family, Command, Structure, What};
use crate::noads::{box_field, new_noad, MItem, Noad, DISPLAY_STYLE, ORD_NOAD, TEXT_STYLE};
use crate::nodes::{
    new_kern, new_null_box, new_rule, BoxNode, GlueNode, GlueSpec, Node, Tag, NORMAL,
};
use crate::pack::hpack_natural;
use crate::parse::atom::{Atom, AtomKind};
use crate::parse::{AtomId, AtomType, BranchName, ParseMode, Tree};
use crate::MathEnv;
use crate::Typesetter;
use std::cell::RefCell;
use tables::{ArrayParams, Ctx, BASE_CTX, PT};

/// How an atom's style is bold: the bold alphabet (`\mathbf`, its variant normal) or bold symbols (`\bm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bold {
    Alphabet,
    Symbols,
}

/// The table entry of a name as written (`\alpha`, `(`); None for "" and names the table does not know.
pub fn entry_of(written: &str) -> Option<&'static Command> {
    if written.is_empty() {
        return None;
    }
    commands::lookup(written)
}

/// The structure kind an entry is laid out as: its structure, its structure form (LaTeX's `\sin` beside
/// physics' reading), or the layout of a defined command (`\pmod`).
pub fn structure_of(c: &'static Command) -> Option<Structure> {
    match &c.what {
        What::Defined(d) => d.layout,
        _ => c.forms().find_map(|(_, what)| match what {
            What::Structure(s) => Some(*s),
            _ => None,
        }),
    }
}

/// The structure kind of a name as written.
pub fn kind_of_name(written: &str) -> Option<Structure> {
    entry_of(written).and_then(structure_of)
}

/// Run tags are numbers with this bit set (atom ids never have it).
pub const RUN_TAG_BIT: u32 = 1 << 31;

/// The tag of an atom.
pub fn tg(a: AtomId) -> Tag {
    Some(a.0)
}

pub fn noad_item(n: Noad) -> MItem {
    MItem::Noad(Box::new(n))
}

pub fn style_item(style: i64, tag: Tag) -> MItem {
    MItem::Style { style, tag }
}

pub fn glue_item(spec: GlueSpec, subtype: u8, tag: Tag) -> Node {
    Node::Glue(GlueNode {
        spec,
        subtype,
        leader: None,
        tag,
    })
}

/// The converter of one formula.
pub struct Adapter<'a> {
    pub eng: &'a Engine,
    pub tree: &'a Tree,
    /// atoms drawn with a contour oval over their integral signs (\oiiint)
    pub ovals: RefCell<Vec<u32>>,
    /// the array parameters set before arrays in the current group (\arraystretch, \arraycolsep ...)
    pub array_params: RefCell<ArrayParams>,
    /// the formula is being edited (an empty slot gets an empty box); pictures are never edited
    pub editor: bool,
    pub(crate) fonts: Option<&'a crate::fonts::Fonts>,
    runs: RefCell<Vec<Vec<AtomId>>>,
    error: RefCell<Option<String>>,
}

impl<'a> Adapter<'a> {
    pub fn new(eng: &'a Engine, tree: &'a Tree) -> Adapter<'a> {
        Adapter {
            eng,
            tree,
            ovals: RefCell::new(Vec::new()),
            array_params: RefCell::new(ArrayParams::default()),
            editor: false,
            fonts: None,
            runs: RefCell::new(Vec::new()),
            error: RefCell::new(None),
        }
    }

    // ------------------------------------------------------------ atoms --
    pub fn at(&self, a: AtomId) -> &'a Atom {
        self.tree.atom(a)
    }
    pub fn ty(&self, a: AtomId) -> Option<AtomType> {
        self.tree.type_of(a)
    }
    pub fn is(&self, a: AtomId, t: AtomType) -> bool {
        self.tree.is(a, t)
    }
    pub fn cmd(&self, a: AtomId) -> &'a str {
        &self.at(a).command
    }
    /// The table entry of an atom's command (None for an atom without one, or a name the table does not know).
    pub fn entry(&self, a: AtomId) -> Option<&'static Command> {
        entry_of(self.cmd(a))
    }
    /// The structure kind an atom's command is laid out as (a structure, a structure form, or the layout of a
    /// defined command).
    pub fn kind_of(&self, a: AtomId) -> Option<Structure> {
        self.entry(a).and_then(structure_of)
    }
    /// The symbol data of an atom's command.
    pub fn symbol_of(&self, a: AtomId) -> Option<&'static commands::Symbol> {
        commands::symbol_named(self.cmd(a))
    }
    pub fn value(&self, a: AtomId) -> Option<&'a str> {
        self.at(a).value.as_deref()
    }
    pub fn mode(&self, a: AtomId) -> ParseMode {
        self.at(a).mode
    }
    pub fn style_str(&self, a: AtomId, key: &str) -> Option<&'a str> {
        self.at(a).style.str(key)
    }
    pub fn color(&self, a: AtomId) -> Option<&'a str> {
        self.style_str(a, "color")
    }
    pub fn parent(&self, a: AtomId) -> Option<AtomId> {
        self.at(a).parent
    }
    pub fn kind(&self, a: AtomId) -> &'a AtomKind {
        &self.at(a).kind
    }
    /// A named branch, its `first` atom included (None when the atom has no such branch).
    pub fn branch(&self, a: AtomId, name: BranchName) -> Option<&'a Vec<AtomId>> {
        self.tree.branch(a, name)
    }
    pub fn body(&self, a: AtomId) -> Option<&'a [AtomId]> {
        self.branch(a, BranchName::Body).map(Vec::as_slice)
    }
    /// The atoms of a branch without its `first` atom.
    pub fn visible(&self, atoms: Option<&[AtomId]>) -> Vec<AtomId> {
        atoms
            .unwrap_or(&[])
            .iter()
            .copied()
            .filter(|&x| !self.is(x, AtomType::First))
            .collect()
    }
    /// The atoms of a list with each inline definition's macro atom replaced by its body, as if the body stood
    /// in its place (one with scripts of its own stays).
    pub fn inline_bodies(&self, atoms: Vec<AtomId>) -> Vec<AtomId> {
        let mut out = Vec::with_capacity(atoms.len());
        for a in atoms {
            if self.is_inline(a) && !self.has_scripts(a) {
                out.extend(self.inline_bodies(self.visible(self.body(a))));
            } else {
                out.push(a);
            }
        }
        out
    }
    /// The parent of an atom, an inline definition's macro atom left out.
    pub fn list_parent(&self, a: AtomId) -> Option<AtomId> {
        let mut parent = self.parent(a);
        while let Some(p) = parent.filter(|&p| self.is_inline(p)) {
            parent = self.parent(p);
        }
        parent
    }
    pub fn non_empty(&self, atoms: Option<&[AtomId]>) -> bool {
        atoms
            .unwrap_or(&[])
            .iter()
            .any(|&x| !self.is(x, AtomType::First))
    }

    /// The tag of a run of atoms sharing a wrapper.
    pub fn run_tag(&self, run: &[AtomId]) -> Tag {
        let mut runs = self.runs.borrow_mut();
        runs.push(run.to_vec());
        Some(RUN_TAG_BIT | (runs.len() as u32 - 1))
    }

    /// The atom a tag stands for (None for run tags).
    pub fn tag_atom(tag: Tag) -> Option<AtomId> {
        tag.filter(|t| t & RUN_TAG_BIT == 0).map(AtomId)
    }

    /// Record an error that makes the formula unusable (the original throws); the first one is kept.
    pub fn fail(&self, message: String) {
        // the font cache's error, as the original's cache throws it
        let message = match message.strip_prefix("no metrics for the font ") {
            Some(name) => format!("TexType layout: missing font metrics {name}"),
            None => message,
        };
        let mut e = self.error.borrow_mut();
        if e.is_none() {
            *e = Some(message);
        }
    }
    pub fn take_error(&self) -> Option<String> {
        self.error.borrow_mut().take()
    }

    // ------------------------------------------------------------ entry --
    /// A whole formula: `$\displaystyle ...$` or `$...$`.
    pub fn formula(&self, atoms: &[AtomId], display: bool) -> Vec<MItem> {
        self.ovals.borrow_mut().clear();
        let mut out = vec![style_item(
            if display { DISPLAY_STYLE } else { TEXT_STYLE },
            None,
        )];
        let ctx = Ctx {
            display,
            ..BASE_CTX
        };
        // a display's own \tag goes to the right end of its line
        let tag = if display {
            atoms
                .iter()
                .copied()
                .find(|&x| tables::is_tag_atom(self.tree, x))
        } else {
            None
        };
        if let Some(tag) = tag {
            let rest: Vec<AtomId> = atoms
                .iter()
                .copied()
                .filter(|&x| !tables::is_tag_atom(self.tree, x))
                .collect();
            out.push(self.tagged_display(&rest, tag, ctx));
            return out;
        }
        out.extend(self.list(Some(atoms), ctx));
        out
    }

    // ------------------------------------------------------------ lists --
    /// A math list (the contents of a branch).
    pub fn list(&self, atoms: Option<&[AtomId]>, ctx: Ctx) -> Vec<MItem> {
        // a group: array parameters set in it (\renewcommand{\arraystretch}...) end with it
        let saved = self.array_params.borrow().clone();
        let mut out = Vec::new();
        let visible = self.inline_bodies(self.visible(atoms));
        // Background runs first (\colorbox), then style runs, as the kernel's LaTeX serializer forms them.
        for run in self.style_runs(&visible, Some(ctx), true) {
            let Some(bg) = self.background_of(run[0]) else {
                self.coloured_runs(&run, ctx, &mut out);
                continue;
            };
            // xcolor \colorbox{c}{...}: its argument is set in text mode
            let tag = self.run_tag(&run);
            let content = if self.mode(run[0]) == ParseMode::Text {
                self.text_run_box(&run, 0)
            } else {
                let mut items = Vec::new();
                self.coloured_runs(&run, ctx, &mut items);
                self.math_box(items, TEXT_STYLE, tag)
            };
            out.extend(self.color_box(content, bg, tag));
        }
        let first = atoms.and_then(|a| a.first().copied());
        if self.editor && out.is_empty() {
            if let Some(first) = first.filter(|&f| self.is(f, AtomType::First)) {
                let mut empty = new_null_box(None);
                empty.first_tag = tg(first);
                out.push(noad_item(self.box_noad(empty, None)));
            }
        }
        *self.array_params.borrow_mut() = saved;
        out
    }

    /// A background colour the atom does not inherit from its parent (\colorbox).
    pub fn background_of(&self, a: AtomId) -> Option<&'a str> {
        let bg = self.style_str(a, "backgroundColor")?;
        if bg.is_empty() || bg == "none" {
            return None;
        }
        let inherited = self
            .parent(a)
            .and_then(|p| self.style_str(p, "backgroundColor"))
            == Some(bg);
        if inherited {
            None
        } else {
            Some(bg)
        }
    }

    /// xcolor \color@b@x: \setbox0\hbox{\kern\fboxsep #1\kern\fboxsep}, its height and depth grown by \fboxsep,
    /// then a rule of that size in the colour, \hskip-\wd0, and the box.
    pub fn color_box(&self, content: BoxNode, color: &str, tag: Tag) -> Vec<MItem> {
        let fboxsep = 3 * PT;
        let mut box0 = hpack_natural(
            vec![
                new_kern(fboxsep, tag),
                Node::Box(content),
                new_kern(fboxsep, tag),
            ],
            tag,
        );
        box0.height += fboxsep;
        box0.depth += fboxsep;
        let mut block = new_rule(tag);
        block.width = box0.width;
        block.height = box0.height;
        block.depth = box0.depth;
        block.color = Some(color.to_string());
        let back = glue_item(align::glue(-box0.width), NORMAL, tag);
        vec![
            MItem::Node(Node::Rule(block)),
            MItem::Node(back),
            noad_item(self.box_noad(box0, tag)),
        ]
    }

    /// Split atoms into runs that serialize to one style command (or one background).
    pub fn style_runs(
        &self,
        atoms: &[AtomId],
        ctx: Option<Ctx>,
        background: bool,
    ) -> Vec<Vec<AtomId>> {
        let mut runs: Vec<Vec<AtomId>> = Vec::new();
        let mut cur: Vec<AtomId> = Vec::new();
        let mut key = String::new();
        for &a in atoms {
            let k = if background {
                match self.background_of(a) {
                    Some(bg) => format!(
                        "{bg}|{}",
                        if self.mode(a) == ParseMode::Text {
                            "text"
                        } else {
                            "math"
                        }
                    ),
                    None => String::new(),
                }
            } else {
                self.style_key(a, ctx)
            };
            if !cur.is_empty() && k != key {
                runs.push(std::mem::take(&mut cur));
            }
            key = k;
            cur.push(a);
        }
        if !cur.is_empty() {
            runs.push(cur);
        }
        runs
    }

    pub fn style_key(&self, a: AtomId, ctx: Option<Ctx>) -> String {
        // A script carrier styled like its base stays in the base's run, so the script attaches to the base inside
        // the style group; styled otherwise it starts a run and attaches to the group before it.
        if ctx.is_some_and(|c| c.operator) {
            return "op".into();
        }
        let s = |k: &str| self.style_str(a, k).unwrap_or("");
        if self.mode(a) == ParseMode::Text {
            return format!(
                "text|{}|{}|{}|{}",
                s("color"),
                s("fontSeries"),
                s("fontShape"),
                s("fontFamily")
            );
        }
        if self.is(a, AtomType::Latex) || self.mode(a) == ParseMode::Latex {
            return "latex".into();
        }
        if let Some(face) = ctx.and_then(|c| self.unicode_face(a, c)) {
            return format!("unicode|{}|{face:?}", s("color"));
        }
        format!(
            "{}|{}|{}|{:?}",
            self.mode(a).as_str(),
            s("color"),
            self.alphabet(a).map_or("", |(c, _)| c.names[0]),
            self.bold(a)
        )
    }

    /// The math alphabet entry the serializer writes for an atom's style, and its family.
    pub fn alphabet(&self, a: AtomId) -> Option<(&'static Command, Family)> {
        let st = &self.at(a).style;
        let key = crate::parse::serialize::alphabet_key(st.str("variant")?, st.str("variantStyle"));
        let c = commands::alphabet_written(&key)?;
        match c.what {
            What::Structure(Structure::Style {
                alphabet: Some(alphabet),
                ..
            }) => Some((c, alphabet.family)),
            _ => None,
        }
    }

    /// The family a math alphabet selects (`bbm`: inside bbm.sty's `\mathbbm`, whose `\mathbb` is its own).
    pub fn alphabet_fam(&self, family: Family, bbm: bool) -> i64 {
        let role = &self.eng.role;
        match family {
            Family::Bm => role.bm,
            Family::Bb if bbm => tables::fam::BBM,
            _ => Some(role.family(family))
                .filter(|&f| f != tables::NONE)
                .unwrap_or(-1),
        }
    }

    /// How an atom's style is bold, as the serializer writes it.
    pub fn bold(&self, a: AtomId) -> Option<Bold> {
        let st = &self.at(a).style;
        if self.mode(a) != ParseMode::Math {
            return None;
        }
        if st.str("variantStyle") != Some("bold") {
            return None;
        }
        if st.str("variant") == Some("normal") {
            Some(Bold::Alphabet)
        } else {
            Some(Bold::Symbols)
        }
    }

    /// Atoms of one background as the kernel serializes their styles: \textcolor groups around the alphabet and
    /// weight groups, so a colour does not split a + b, and each script stays with its base.
    pub fn coloured_runs(&self, atoms: &[AtomId], ctx: Ctx, out: &mut Vec<MItem>) {
        for run in self.colour_runs(atoms, ctx) {
            let first = run[0];
            let color = self.color(first).filter(|c| !c.is_empty());
            // a colour its parent already has makes no group
            let inherited =
                color.is_some() && color == self.list_parent(first).and_then(|p| self.color(p));
            if color.is_none()
                || inherited
                || ctx.operator
                || self.is(first, AtomType::Latex)
                || self.mode(first) == ParseMode::Latex
            {
                for r in self.style_runs(&run, Some(ctx), false) {
                    self.styled_run(&r, ctx, out, inherited);
                }
                continue;
            }
            let mut rest: &[AtomId] = &run;
            if self.is(rest[0], AtomType::Subsup) {
                // a script coloured apart from its base attaches to what is before it
                self.atom(rest[0], ctx, out);
                rest = &rest[1..];
                if rest.is_empty() {
                    continue;
                }
            }
            let mut items = Vec::new();
            for r in self.style_runs(rest, Some(ctx), false) {
                self.styled_run(&r, ctx, &mut items, true);
            }
            let tag = self.run_tag(rest);
            out.push(noad_item(self.group_noad(items, tag)));
        }
    }

    pub fn colour_runs(&self, atoms: &[AtomId], ctx: Ctx) -> Vec<Vec<AtomId>> {
        let mut runs: Vec<Vec<AtomId>> = Vec::new();
        let mut cur: Vec<AtomId> = Vec::new();
        let mut key = "";
        for &a in atoms {
            let k = if ctx.operator {
                "op"
            } else {
                self.color(a).unwrap_or("")
            };
            if !cur.is_empty() && k != key {
                runs.push(std::mem::take(&mut cur));
            }
            key = k;
            cur.push(a);
        }
        if !cur.is_empty() {
            runs.push(cur);
        }
        runs
    }

    /// Convert a style run; wrap it in the group its style command makes (`colour_done`: inside its colour group).
    pub fn styled_run(&self, run: &[AtomId], ctx: Ctx, out: &mut Vec<MItem>, colour_done: bool) {
        let first = run[0];
        if ctx.operator {
            for &a in run {
                self.atom(a, ctx, out);
            }
            return;
        }
        if self.is(first, AtomType::Subsup) {
            // a script styled apart from its base attaches to what is before it
            self.atom(first, ctx, out);
            if run.len() > 1 {
                self.styled_run(&run[1..], ctx, out, colour_done);
            }
            return;
        }
        if self.mode(first) == ParseMode::Text {
            out.push(noad_item(self.text_run(run)));
            return;
        }
        if self.is(first, AtomType::Latex) || self.mode(first) == ParseMode::Latex {
            for &a in run {
                out.push(self.latex_input(a));
            }
            return;
        }
        if let Some(face) = self.unicode_face(first, ctx) {
            self.unicode_run(run, face, ctx, out, colour_done);
            return;
        }
        let alphabet = self.alphabet(first).map(|(_, family)| family);
        let bold = self.bold(first);
        let color = if colour_done {
            None
        } else {
            self.color(first).filter(|c| !c.is_empty())
        };
        if alphabet.is_none() && bold.is_none() && color.is_none() {
            for &a in run {
                self.atom(a, ctx, out);
            }
            return;
        }
        // The command wraps the run in braces (a math group); colour adds its specials inside that group.
        let mut inner = ctx;
        // an alphabet set inside a unicode-math alphabet's argument wins over it
        if ctx.unicode.is_some_and(|u| u.style != (alphabet, bold)) {
            inner.unicode = None;
        }
        if let Some(family) = alphabet {
            inner.fam = self.alphabet_fam(family, ctx.bbm);
        }
        match bold {
            Some(Bold::Alphabet) => inner.fam = self.eng.role.bf,
            Some(Bold::Symbols) => inner.bold = true,
            None => {}
        }
        let mut items = Vec::new();
        for &a in run {
            self.atom(a, inner, &mut items);
        }
        // bm.sty sets each symbol of \bm{...} in its bold font with its own math class, without a group
        if bold == Some(Bold::Symbols) && alphabet.is_none() && color.is_none() {
            out.extend(items);
            return;
        }
        let tag = self.run_tag(run);
        out.push(noad_item(self.group_noad(items, tag)));
    }

    // ----------------------------------------------------- editor atoms --
    /// A placeholder takes the place of an x: the formula is laid out as if an x were there.
    pub fn placeholder(&self, a: AtomId, ctx: Ctx) -> MItem {
        let code = self.math_code_of("x", ctx).unwrap_or(0x7178);
        self.math_char(code, ctx, tg(a))
    }

    /// Unknown construct: its body (if any) as a group, else its value.
    pub fn fallback(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        if let Some(body) = self.body(a) {
            let list = self.list(Some(body), ctx);
            return vec![noad_item(self.group_noad(list, tg(a)))];
        }
        if self.value(a).is_some() || !self.cmd(a).is_empty() {
            return self.symbol(a, ctx);
        }
        Vec::new()
    }

    // ---------------------------------------------------------- helpers --
    /// \hbox{$\m@th ...$}: typeset a math list from a starting style.
    pub fn math_box(&self, list: Vec<MItem>, style: i64, tag: Tag) -> BoxNode {
        self.math_box_in(list, style, tag, &self.eng.env)
    }

    pub fn math_box_in(
        &self,
        mut list: Vec<MItem>,
        style: i64,
        tag: Tag,
        env: &MathEnv,
    ) -> BoxNode {
        let h = self.typeset(&mut list, style, env);
        let on = || Node::Math {
            width: 0,
            subtype: 0,
            tag,
        };
        let mut nodes = vec![on()];
        nodes.extend(h);
        nodes.push(on());
        hpack_natural(nodes, tag)
    }

    /// mlist_to_hlist without penalties; an error is recorded and gives an empty list.
    pub fn typeset(&self, list: &mut Vec<MItem>, style: i64, env: &MathEnv) -> Vec<Node> {
        match Typesetter::new(env).mlist_to_hlist(list, style, false) {
            Ok(h) => h,
            Err(e) => {
                self.fail(e);
                Vec::new()
            }
        }
    }

    pub fn box_noad(&self, b: BoxNode, tag: Tag) -> Noad {
        self.box_noad_of(b, tag, ORD_NOAD)
    }

    pub fn box_noad_of(&self, b: BoxNode, tag: Tag, kind: u8) -> Noad {
        let mut n = new_noad(kind, tag);
        n.nucleus = box_field(b);
        n
    }

    pub fn style_list(&self, style: i64, a: AtomId, items: Vec<MItem>) -> Vec<MItem> {
        let mut out = vec![style_item(style, tg(a))];
        out.extend(items);
        out
    }
}
