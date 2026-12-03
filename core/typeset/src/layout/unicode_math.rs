//! unicode-math's alphabets (`\symbf` ...): each character of the argument drawn by its kind (Latin, Greek,
//! digit) with the profile's fonts, as the alphabet's entry says; runs of one face are set as the pdfLaTeX alphabet
//! they stand for (`\mathbf{...}`, bm's `\boldsymbol`).

use super::tables::{fam, Ctx, UnicodeScope};
use super::{noad_item, Adapter};
use crate::commands::kinds::{Face, Letter, UnicodeAlphabet};
use crate::commands::{self, Package, What};
use crate::noads::MItem;
use crate::parse::{AtomId, AtomType, ParseMode};

impl Adapter<'_> {
    /// The argument of a unicode-math alphabet, in the list it stands in (no group of its own).
    pub fn unicode_alphabet(&self, a: AtomId, alphabet: UnicodeAlphabet, ctx: Ctx) -> Vec<MItem> {
        let scope = UnicodeScope {
            alphabet,
            fam: ctx.fam,
            bold: ctx.bold,
            bbm: ctx.bbm,
            style: (self.alphabet(a).map(|(_, f)| f), self.bold(a)),
        };
        let inner = Ctx {
            unicode: Some(scope),
            ..ctx
        };
        self.list(self.body(a), inner)
    }

    /// How a character inside a unicode-math alphabet is drawn; None for other atoms and for a character in an
    /// alphabet set inside the argument.
    pub fn unicode_face(&self, a: AtomId, ctx: Ctx) -> Option<Face> {
        let scope = ctx.unicode?;
        if self.mode(a) != ParseMode::Math || !self.is(a, AtomType::Mord) {
            return None;
        }
        if (self.alphabet(a).map(|(_, f)| f), self.bold(a)) != scope.style {
            return None;
        }
        scope.alphabet.face(self.single_char(a)?)
    }

    fn single_char(&self, a: AtomId) -> Option<char> {
        let mut chars = self.value(a)?.chars();
        let ch = chars.next()?;
        chars.next().is_none().then_some(ch)
    }

    /// A run of characters of one face: in the face's family (a group, as the math alphabet command makes) and in
    /// bold symbols (bm: no group), from the context at the alphabet's command.
    pub fn unicode_run(
        &self,
        run: &[AtomId],
        face: Face,
        ctx: Ctx,
        out: &mut Vec<MItem>,
        colour_done: bool,
    ) {
        let Some(scope) = ctx.unicode else {
            return;
        };
        let mut inner = Ctx {
            fam: scope.fam,
            bold: scope.bold || face.bold,
            bbm: scope.bbm,
            ..ctx
        };
        let group = match face.letter {
            Letter::Alphabet(family) => {
                inner.fam = self.alphabet_fam(family, inner.bbm);
                true
            }
            Letter::Bbm => {
                inner.bbm = self.eng.fams.contains_key(&fam::BBM);
                inner.fam = self.alphabet_fam(commands::kinds::Family::Bb, inner.bbm);
                true
            }
            Letter::Kept | Letter::Symbol(_) => false,
        };
        let mut items = Vec::new();
        for &a in run {
            match face.letter {
                Letter::Symbol(package) => self.package_letter(a, package, inner, &mut items),
                _ => self.atom(a, inner, &mut items),
            }
        }
        let color = !colour_done && self.color(run[0]).is_some_and(|c| !c.is_empty());
        if !group && !color {
            out.extend(items);
            return;
        }
        let tag = self.run_tag(run);
        out.push(noad_item(self.group_noad(items, tag)));
    }

    /// A character drawn as a package's symbol of the same character (upgreek's `\upalpha` for α), with its
    /// scripts; as it stands when the package has none.
    fn package_letter(&self, a: AtomId, package: Package, ctx: Ctx, out: &mut Vec<MItem>) {
        let ch = self.single_char(a);
        let found = commands::all().find_map(|c| match &c.what {
            What::Symbol(s) if c.package == package && s.char.is_some() && s.char == ch => {
                Some((c, s))
            }
            _ => None,
        });
        let Some((c, symbol)) = found else {
            self.atom(a, ctx, out);
            return;
        };
        let name = format!("\\{}", c.names[0]);
        let mut keys = vec![name.as_str()];
        keys.extend(self.value(a));
        out.extend(self.symbol_by(a, &keys, Some(symbol), ctx));
        if self.has_scripts(a) {
            self.attach_scripts(out, a, ctx, false);
        }
    }
}
