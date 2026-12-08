//! The command table: one entry per LaTeX command, character or environment, one file per package (docs/COMMANDS.md).
//! An entry holds data and parameters; the code that reads and lays out each kind stays in parse/ and layout/.
//!
//! The table holds the symbols (commands and characters of one code point), the structures (commands with
//! arguments, switches), the environments, the commands defined by other LaTeX (the default macros) and the
//! package commands, read as their packages define them (signature and body) or read them (code); the parser's
//! registry and macro lookup read them from here.
//!
//! The table is built in a fixed package order, as a preamble loads packages. A name is unique among the entries of
//! its kind and mode (commands, characters, environments), unless the later entry says `replaces`.

pub mod args;
mod catalogue;
pub use catalogue::{catalogue, row, CatalogueRow, Editor, Tab};
pub mod kinds;
mod mathml;

mod amsmath;
mod amssymb;
mod arydshln;
mod bbm;
mod bm;
mod booktabs;
mod braket;
mod cancel;
mod esint;
mod input;
mod latex;
mod latex_structures;
mod latex_text;
mod mathrsfs;
mod mathtools;
mod mhchem;
mod multirow;
pub mod newtx;
mod own;
mod physics;
mod siunitx;
mod stmaryrd;
mod tensor;
mod texvc;
mod unicode_math;
mod upgreek;
mod xcolor;

use std::collections::HashMap;
use std::sync::OnceLock;

pub use kinds::{Environment, Reading, Rows, Structure};
pub use mathml::{mi, mo, mtext, named_operator, MathMl, Token};

use kinds::Dots;

/// One command (or character, or environment) and everything TexType knows about it.
#[derive(Clone, Copy, Debug)]
pub struct Command {
    /// without the backslash; [0] is the name TexType writes and looks recorded data up by, the rest are aliases
    pub names: &'static [&'static str],
    pub package: Package,
    pub mode: Mode,
    /// the arguments, as xparse letters (`m`, `o`, `s`, `g`, `t<token>`, `d<open><close>`), each with a slot kind
    /// after `:` (`m:colspec`, `o:position`, `m:si-unit`); see args.rs. A structure or reading that reads its own
    /// arguments keeps them here as the names of what it reads.
    pub args: &'static str,
    pub what: What,
    /// the one other package that also defines a name of this entry
    pub replaces: Option<Package>,
    /// what TexType writes back
    pub latex: Latex,
    /// LaTeX -> MathML in Rust (phase 2)
    pub mathml: Option<MathMl>,
    /// only where MathML -> OMML is not enough (phase 3)
    pub word: Option<Word>,
    /// the editor's catalogue rows (tab, template, preview, names, words, priority), once the editor reads the table
    pub editor: &'static [Editor],
    /// formulas that use the command, for the table tests and the LaTeX recording
    pub samples: &'static [&'static str],
    /// a piece other commands are built of (fontmath.ltx's \\relbar, \\joinrel, \\braceld): read and drawn, never
    /// offered while a command is typed
    pub piece: bool,
}

/// What an entry is, and how it is read and laid out.
#[derive(Clone, Copy, Debug)]
pub enum What {
    /// a command of one character (`\alpha`)
    Symbol(Symbol),
    /// a character of the input with its own meaning, found without a backslash (`+`, `(`, `A`)
    Character(Symbol),
    /// a command with arguments, or one that changes the style or mode
    Structure(Structure),
    Environment(Environment),
    /// defined by other LaTeX: `#1`..`#9` its arguments; laid out as its expansion (a macro, or with `xparse` a
    /// package command read by its signature)
    Defined(Defined),
    /// read by its package's code (math mode), laid out as its expansion
    Read(Reading),
    /// readings of one name, the first whose arguments match the input: the package's forms, then (in text
    /// mode, or when the input is no form of the package) LaTeX's or a plain definition
    Forms(&'static [Form]),
    /// laid out from the profile's recorded data of names[0]; TexType models nothing more. The parser does not
    /// read it yet (an unknown command that keeps its name); a profile with no recording of it cannot draw it.
    Recorded,
}

/// A command defined by other LaTeX: its body, written with `#1`..`#9` (the arguments of the signature, read as
/// macro arguments: `m`, and a last `g`).
///
/// With `xparse`, a package command as the package defines it (physics.sty, braket.sty, bbm.sty): read in math
/// mode by its whole signature (parse/kinds/kernel_body.rs), each argument an editable slot of the expansion.
/// Its body is LaTeX with `#n` (argument n by its place in the signature: a slot where it first appears, a copy
/// after; inside `\vphantom` a copy only; `#+n` a slot again; a `t` gives its token) and xparse's
/// `\IfBooleanTF{#n}{..}{..}`, `\IfValueTF`, `\IfNoValueTF` (and their `T`, `F` forms). `\begin{<matrix>}#n\end{<matrix>}`
/// makes the slot the matrix (physics' matrix generators written out), `\text{#n}` the text.
#[derive(Clone, Copy, Debug)]
pub struct Defined {
    pub body: &'static str,
    /// the body when the last argument (`g`) is not given
    pub without_last: Option<&'static str>,
    /// written back as its expansion when expanded LaTeX is asked for
    pub expand: bool,
    /// selected as a whole in the editor
    pub capture: bool,
    /// laid out as this kind (the package's own definition) rather than as its expansion
    pub layout: Option<Structure>,
    /// TexType's former text rewrite: read as if its body stood in its place (arguments put in as written, the
    /// body laid out even where the profile records the name, expanded where it is read as an argument)
    pub inline: bool,
    /// the character that reads as this command when typed (U+2254 is `\coloneq`)
    pub typed: Option<char>,
    /// a package command read by its signature (above)
    pub xparse: bool,
}

/// One reading of a name with several: its arguments and what it is (`Read`, `Defined` or `Structure`).
#[derive(Clone, Copy, Debug)]
pub struct Form {
    pub args: &'static str,
    pub what: What,
}

/// A symbol: its class and code point. Laid out from the profile's recorded meaning of names[0].
#[derive(Clone, Copy, Debug)]
pub struct Symbol {
    pub class: Class,
    pub char: Option<char>,
    /// when the profile has no recording of the name: these commands in a row (`\not\equiv`), each drawn from the
    /// profile's recording, as LaTeX draws them
    pub fallback: Option<&'static str>,
    /// drawn from the AMS symbol fonts in the editor
    pub ams: bool,
    /// when several entries have this character, the one a typed character is read as (else the first)
    pub preferred: bool,
    /// how the layout draws it beyond the recorded meaning
    pub draw: Draw,
    /// the name its recorded meaning is looked up by, when not names[0] (LaTeX's `\|` is `\Vert`)
    pub recorded: Option<&'static str>,
    /// how it is made as a delimiter when its own recorded meaning is no delimiter
    pub delimiter: Option<Delimiter>,
    /// one of amsmath's right delimiters (`\rightdelim@`): dots before it add a thin space
    pub right_delim: bool,
}

/// How the layout draws a symbol beyond (or before) its recorded meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// from the profile's recorded meaning (or math list) only
    Recorded,
    /// when the profile has no recording of it: this glyph of a package's font, its class and position
    Glyph {
        font: Font,
        class: u8,
        code: u8,
        /// a delimiter's large form in the same font
        large: Option<u8>,
    },
    /// when the profile has no recording of it: symbols in a row, each recorded or a glyph of the font
    /// (stmaryrd's `\def\Mapsto{\Mapstochar\Rightarrow}`)
    Parts(Font, &'static [Part]),
    /// whenever the profile has the outline font: this sign of it as a relation, and another after `\not`
    Outline { font: Font, code: u8, negated: u8 },
    /// amsmath's dots
    Dots(Dots),
    /// this many primes
    Primes(u8),
}

/// A part of a symbol made of several: a recorded symbol, else this position of the entry's font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub glyph: Option<u16>,
}

/// The fonts of packages the layout draws symbols from (when the profile has them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// stmaryrd's St Mary Road font
    Stmaryrd,
    /// upgreek's Euler Roman
    Euler,
    /// exam-zh's signs, drawn from outlines
    ExamZh,
}

/// How a symbol is made as a delimiter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delimiter {
    /// as this other name's delimiter (mathtools' `\lparen` is `(`)
    Like(&'static str),
    /// fontmath.ltx's delimiter, missing from the recorded meanings: small and large character, each in the
    /// symbols (`false`) or the largesymbols (`true`) family
    Fontmath {
        small: (bool, u8),
        large: (bool, u8),
    },
}

/// TeX's math classes (`space`: a space character, as `\ ` and `~`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
    Space,
}

/// Where a command may be used. In text a symbol is an ordinary character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Math,
    Text,
    Both,
}

/// The packages, in the order the table is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    Latex,
    Amsmath,
    Amssymb,
    Mathtools,
    Bm,
    Xcolor,
    Mathrsfs,
    Stmaryrd,
    Upgreek,
    Esint,
    Cancel,
    Physics,
    Braket,
    Bbm,
    Siunitx,
    Derivative,
    Mhchem,
    Tensor,
    Booktabs,
    Arydshln,
    Multirow,
    Newtx,
    ExamZh,
    UnicodeMath,
    /// spellings of MathJax and texvc (`\lt`, `\R`)
    Texvc,
    /// spellings no package defines (`\bold`, `\euro`)
    Input,
    /// TexType's own commands (`\placeholder`)
    Own,
}

/// What TexType writes back for a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Latex {
    /// the name as the user wrote it
    AsWritten,
    /// names[0]
    Canonical,
}

/// Word's own form of an entry (phase 3).
#[derive(Clone, Copy, Debug)]
pub enum Word {}

/// Every entry, in table order.
pub fn all() -> impl Iterator<Item = &'static Command> {
    [
        latex::COMMANDS,
        latex_structures::COMMANDS,
        latex_text::COMMANDS,
        amsmath::COMMANDS,
        amssymb::COMMANDS,
        mathtools::COMMANDS,
        bm::COMMANDS,
        xcolor::COMMANDS,
        mathrsfs::COMMANDS,
        stmaryrd::COMMANDS,
        upgreek::COMMANDS,
        esint::COMMANDS,
        cancel::COMMANDS,
        physics::COMMANDS,
        braket::COMMANDS,
        bbm::COMMANDS,
        siunitx::COMMANDS,
        mhchem::COMMANDS,
        tensor::COMMANDS,
        booktabs::COMMANDS,
        arydshln::COMMANDS,
        multirow::COMMANDS,
        newtx::COMMANDS,
        unicode_math::COMMANDS,
        texvc::COMMANDS,
        input::COMMANDS,
        own::COMMANDS,
    ]
    .into_iter()
    .flatten()
}

/// The entry of a command name (without the backslash) that is not a symbol: a structure, a defined command, a
/// package command.
pub fn command(name: &str) -> Option<&'static Command> {
    static INDEX: OnceLock<HashMap<&'static str, &'static Command>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for c in all() {
                if matches!(
                    c.what,
                    What::Structure(_) | What::Defined(_) | What::Read(_) | What::Forms(_)
                ) {
                    for &name in c.names {
                        index.insert(name, c);
                    }
                }
            }
            index
        })
        .get(name)
        .copied()
}

/// The structure of a command name (without the backslash), if it is one or has one among its forms.
pub fn structure_of(name: &str) -> Option<&'static Structure> {
    command(name)?.forms().find_map(|(_, what)| match what {
        What::Structure(s) => Some(s),
        _ => None,
    })
}

/// The macro definition of a command name (without the backslash), if it is defined by other LaTeX or has such a
/// form, with its signature.
pub fn defined_of(name: &str) -> Option<(&'static str, &'static Defined)> {
    command(name)?.forms().find_map(|(args, what)| match what {
        What::Defined(d) if !d.xparse => Some((args, d)),
        _ => None,
    })
}

/// The package forms of a command name (without the backslash), read in math mode before anything else: its
/// readings and its definitions read by their signature, in order.
pub fn package_forms_of(
    name: &str,
) -> impl Iterator<Item = (&'static str, &'static What)> + 'static {
    command(name)
        .into_iter()
        .flat_map(Command::forms)
        .filter(|(_, what)| match what {
            What::Read(_) => true,
            What::Defined(d) => d.xparse,
            _ => false,
        })
}

/// The entry of a name as written in the input: a command with its backslash (`\alpha`, `\frac`, `\tag*`) or a
/// character (`(`). A command that is a symbol in math mode is found before one in text mode.
pub fn lookup(written: &str) -> Option<&'static Command> {
    static INDEX: OnceLock<HashMap<String, &'static Command>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index: HashMap<String, &'static Command> = HashMap::new();
            let mut text: Vec<(String, &'static Command)> = Vec::new();
            for c in all() {
                let key = |name: &str| match c.what {
                    What::Character(_) => name.to_string(),
                    _ => format!("\\{name}"),
                };
                match &c.what {
                    What::Environment(_) => continue,
                    What::Symbol(_) if c.mode == Mode::Text => {
                        text.extend(c.names.iter().map(|n| (key(n), c)));
                        continue;
                    }
                    _ => {}
                }
                for name in c.names {
                    index.entry(key(name)).or_insert(c);
                }
            }
            for (name, c) in text {
                index.entry(name).or_insert(c);
            }
            index
        })
        .get(written)
        .copied()
}

/// The symbol of a name as written (`\alpha`, `(`), the math one before the text one.
pub fn symbol_named(written: &str) -> Option<&'static Symbol> {
    static INDEX: OnceLock<HashMap<String, &'static Symbol>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index: HashMap<String, &'static Symbol> = HashMap::new();
            for text in [false, true] {
                for c in all() {
                    let (What::Symbol(s) | What::Character(s)) = &c.what else {
                        continue;
                    };
                    if (c.mode == Mode::Text) != text {
                        continue;
                    }
                    for name in c.names {
                        let key = match c.what {
                            What::Character(_) => name.to_string(),
                            _ => format!("\\{name}"),
                        };
                        index.entry(key).or_insert(s);
                    }
                }
            }
            index
        })
        .get(written)
        .copied()
}

/// The command a typed character reads as when it is a defined command (U+2254: `\coloneq`), with its backslash.
pub fn typed_command(ch: char) -> Option<&'static str> {
    static INDEX: OnceLock<HashMap<char, String>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for c in all() {
                if let What::Defined(Defined { typed: Some(t), .. }) = c.what {
                    index
                        .entry(t)
                        .or_insert_with(|| format!("\\{}", c.names[0]));
                }
            }
            index
        })
        .get(&ch)
        .map(String::as_str)
}

/// A character's class in math, as a typed character is read: its preferred symbol entry's, else its first's.
pub fn class_of_char(ch: char) -> Option<Class> {
    static INDEX: OnceLock<HashMap<char, Class>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for preferred in [true, false] {
                for c in all() {
                    if let What::Symbol(s) | What::Character(s) = &c.what {
                        if c.mode != Mode::Text && (s.preferred || !preferred) {
                            if let Some(x) = s.char {
                                index.entry(x).or_insert(s.class);
                            }
                        }
                    }
                }
            }
            index
        })
        .get(&ch)
        .copied()
}

/// Whether a character is a big operator's (`\sum`, `\int`, `\bigoplus`).
pub fn big_operator(ch: char) -> bool {
    static CHARS: OnceLock<std::collections::HashSet<char>> = OnceLock::new();
    CHARS
        .get_or_init(|| {
            all()
                .filter_map(|c| match c.what {
                    What::Structure(Structure::BigOperator { char, .. }) => Some(char),
                    _ => None,
                })
                .collect()
        })
        .contains(&ch)
}

/// The environment entry of a name.
pub fn environment_of(name: &str) -> Option<&'static Environment> {
    static INDEX: OnceLock<HashMap<&'static str, &'static Environment>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for c in all() {
                if let What::Environment(e) = &c.what {
                    for &name in c.names {
                        index.insert(name, e);
                    }
                }
            }
            index
        })
        .get(name)
        .copied()
}

/// The name an entry's recorded data is looked up by: names[0] as written (with its backslash, a character as
/// itself), or the symbol's own `recorded` name.
pub fn recorded_name(c: &'static Command) -> &'static str {
    static NAMES: OnceLock<HashMap<usize, String>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        all()
            .map(|c| {
                let name = match c.what {
                    What::Symbol(Symbol {
                        recorded: Some(r), ..
                    }) => format!("\\{r}"),
                    What::Character(_) => c.names[0].to_string(),
                    _ => format!("\\{}", c.names[0]),
                };
                (c as *const Command as usize, name)
            })
            .collect()
    });
    names
        .get(&(c as *const Command as usize))
        .map_or("", String::as_str)
}

/// The symbol entry drawn from outlines (`Draw::Outline`) whose character this is.
pub fn outline_of_char(ch: &str) -> Option<&'static Symbol> {
    all().find_map(|c| match &c.what {
        What::Symbol(s)
            if matches!(s.draw, Draw::Outline { .. })
                && s.char.is_some_and(|x| ch.chars().eq([x])) =>
        {
            Some(s)
        }
        _ => None,
    })
}

/// The alphabet entry an atom's style is written back as (its variant, or variant and variant style).
pub fn alphabet_written(style: &str) -> Option<&'static Command> {
    all().find(|c| {
        matches!(c.what, What::Structure(Structure::Style { alphabet: Some(a), .. }) if a.written.contains(&style))
    })
}

/// The alphabet entry of a family role, the first in table order.
pub fn alphabet_of(family: kinds::Family) -> Option<&'static Command> {
    all().find(|c| {
        matches!(c.what, What::Structure(Structure::Style { alphabet: Some(a), .. }) if a.family == family)
    })
}

/// The name TexType writes for the first entry of a structure kind (`\kernelmacroarg` for `Structure::Slot`).
pub fn name_of(structure: Structure) -> &'static str {
    all()
        .find(|c| matches!(c.what, What::Structure(s) if s == structure))
        .map_or("", |c| c.names[0])
}

const fn entry(package: Package, names: &'static [&'static str], what: What) -> Command {
    Command {
        names,
        package,
        mode: Mode::Math,
        args: "",
        what,
        replaces: None,
        latex: Latex::AsWritten,
        mathml: None,
        word: None,
        editor: &[],
        samples: &[],
        piece: false,
    }
}

const fn symbol_of(class: Class, char: char) -> Symbol {
    Symbol {
        class,
        char: Some(char),
        fallback: None,
        ams: false,
        preferred: false,
        draw: Draw::Recorded,
        recorded: None,
        delimiter: None,
        right_delim: false,
    }
}

/// A math symbol command.
pub const fn symbol(
    package: Package,
    names: &'static [&'static str],
    class: Class,
    char: char,
) -> Command {
    entry(package, names, What::Symbol(symbol_of(class, char)))
}

/// A character of math mode with its own meaning.
pub const fn character(
    package: Package,
    names: &'static [&'static str],
    class: Class,
    char: char,
) -> Command {
    entry(package, names, What::Character(symbol_of(class, char)))
}

/// A structure and its arguments.
pub const fn structure(
    package: Package,
    names: &'static [&'static str],
    args: &'static str,
    structure: Structure,
) -> Command {
    let mut c = entry(package, names, What::Structure(structure));
    c.args = args;
    c
}

/// A command defined by other LaTeX (a macro): `#1`.. the arguments of its signature.
pub const fn defined(
    package: Package,
    names: &'static [&'static str],
    args: &'static str,
    body: &'static str,
) -> Command {
    let mut c = entry(package, names, What::Defined(definition(body)));
    c.args = args;
    c
}

/// A definition, not expanded when written back, not selected as a whole.
pub const fn definition(body: &'static str) -> Defined {
    Defined {
        body,
        without_last: None,
        expand: false,
        capture: false,
        layout: None,
        inline: false,
        typed: None,
        xparse: false,
    }
}

/// An entry laid out from the profile's recorded data only.
pub const fn recorded(package: Package, names: &'static [&'static str]) -> Command {
    entry(package, names, What::Recorded)
}

/// A reading of a package, as a form of a command of several.
pub const fn form(args: &'static str, reading: Reading) -> Form {
    Form {
        args,
        what: What::Read(reading),
    }
}

/// A plain definition (a macro), as a form of a command of several: used in text mode, or when the input is no
/// form of the package.
pub const fn definition_form(
    args: &'static str,
    body: &'static str,
    without_last: Option<&'static str>,
    expand: bool,
    capture: bool,
) -> Form {
    Form {
        args,
        what: What::Defined(Defined {
            body,
            without_last,
            expand,
            capture,
            layout: None,
            inline: false,
            typed: None,
            xparse: false,
        }),
    }
}

/// A package command's definition read by its signature (`Defined::xparse`), as a form of a command of several.
pub const fn xparse_form(args: &'static str, body: &'static str) -> Form {
    let mut d = definition(body);
    d.xparse = true;
    Form {
        args,
        what: What::Defined(d),
    }
}

/// A package command defined by a body read by its signature (`Defined::xparse`).
pub const fn xparse(
    package: Package,
    names: &'static [&'static str],
    args: &'static str,
    body: &'static str,
) -> Command {
    let mut d = definition(body);
    d.xparse = true;
    let mut c = entry(package, names, What::Defined(d));
    c.args = args;
    c
}

/// A package command read by its package's reading.
pub const fn read(
    package: Package,
    names: &'static [&'static str],
    args: &'static str,
    reading: Reading,
) -> Command {
    let mut c = entry(package, names, What::Read(reading));
    c.args = args;
    c
}

/// A command of several readings.
pub const fn forms(
    package: Package,
    names: &'static [&'static str],
    forms: &'static [Form],
) -> Command {
    entry(package, names, What::Forms(forms))
}

/// An environment and its arguments.
pub const fn environment(
    package: Package,
    names: &'static [&'static str],
    args: &'static str,
    environment: Environment,
) -> Command {
    let mut c = entry(package, names, What::Environment(environment));
    c.args = args;
    c
}

impl Command {
    /// What the entry is with its signature, one form after the other (one for an entry of one reading).
    pub fn forms(&self) -> impl Iterator<Item = (&'static str, &What)> {
        let (one, many): (Option<(&'static str, &What)>, &'static [Form]) = match &self.what {
            What::Forms(forms) => (None, forms),
            what => (Some((self.args, what)), &[]),
        };
        one.into_iter()
            .chain(many.iter().map(|f| (f.args, &f.what)))
    }

    /// The same definition, written back as its expansion when expanded LaTeX is asked for.
    pub const fn expand(mut self) -> Command {
        if let What::Defined(d) = &mut self.what {
            d.expand = true;
        }
        self
    }

    /// The same definition, laid out as this kind (the package's own definition) rather than as its expansion.
    pub const fn layout(mut self, kind: Structure) -> Command {
        if let What::Defined(d) = &mut self.what {
            d.layout = Some(kind);
        }
        self
    }

    /// The same definition, read as if its body stood in its place (`Defined::inline`).
    pub const fn inline(mut self) -> Command {
        if let What::Defined(d) = &mut self.what {
            d.inline = true;
            d.expand = true;
        }
        self
    }

    /// The same entry with a MathML of its own (`MathMl`).
    pub const fn mathml(mut self, mathml: MathMl) -> Command {
        self.mathml = Some(mathml);
        self
    }

    /// The same symbol, drawn so beyond its recorded meaning.
    pub const fn draw(mut self, draw: Draw) -> Command {
        if let What::Symbol(s) | What::Character(s) = &mut self.what {
            s.draw = draw;
        }
        self
    }

    /// The same symbol, drawn as these commands in a row when the profile has no recording of it.
    pub const fn fallback(mut self, latex: &'static str) -> Command {
        if let What::Symbol(s) = &mut self.what {
            s.fallback = Some(latex);
        }
        self
    }

    /// The same symbol, its recorded meaning looked up by another name (without the backslash).
    pub const fn recorded_as(mut self, name: &'static str) -> Command {
        if let What::Symbol(s) = &mut self.what {
            s.recorded = Some(name);
        }
        self
    }

    /// The same symbol, made so as a delimiter.
    pub const fn delimiter(mut self, delimiter: Delimiter) -> Command {
        if let What::Symbol(s) | What::Character(s) = &mut self.what {
            s.delimiter = Some(delimiter);
        }
        self
    }

    /// The same symbol, one of amsmath's right delimiters.
    pub const fn right_delim(mut self) -> Command {
        if let What::Symbol(s) | What::Character(s) = &mut self.what {
            s.right_delim = true;
        }
        self
    }

    /// The same definition, selected as a whole in the editor.
    pub const fn capture(mut self) -> Command {
        if let What::Defined(d) = &mut self.what {
            d.capture = true;
        }
        self
    }

    /// The same entry, declaring that it replaces the entry of another package with a name of it.
    pub const fn replaces(mut self, package: Package) -> Command {
        self.replaces = Some(package);
        self
    }

    /// The same definition, read for its typed character (the character's only meaning).
    pub const fn typed(mut self, ch: char) -> Command {
        if let What::Defined(d) = &mut self.what {
            d.typed = Some(ch);
        }
        self
    }

    /// The same entry in another mode.
    pub const fn mode(mut self, mode: Mode) -> Command {
        self.mode = mode;
        self
    }

    /// The same symbol, drawn from the AMS fonts in the editor.
    pub const fn ams(mut self) -> Command {
        if let What::Symbol(s) | What::Character(s) = &mut self.what {
            s.ams = true;
        }
        self
    }

    /// The same symbol, read for its typed character before the others of the character.
    /// A piece other commands are built of.
    pub const fn piece(mut self) -> Command {
        self.piece = true;
        self
    }
    /// The editor's catalogue rows of the entry.
    pub const fn editor(mut self, rows: &'static [Editor]) -> Command {
        self.editor = rows;
        self
    }
    pub const fn preferred(mut self) -> Command {
        if let What::Symbol(s) | What::Character(s) = &mut self.what {
            s.preferred = true;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// The namespace of a name: commands, characters and environments apart, by mode.
    fn space(c: &Command) -> &'static str {
        match c.what {
            What::Character(_) => "character",
            What::Environment(_) => "environment",
            _ => "command",
        }
    }

    #[test]
    fn names_are_unique_but_where_an_entry_replaces_another() {
        let mut seen: HashMap<(&str, &str, bool), Package> = HashMap::new();
        for c in all() {
            for &name in c.names {
                for text in [false, true] {
                    // a structure takes its name in both modes: the registry finds it first, and in a mode it
                    // does not work in the name means nothing
                    let used = match c.mode {
                        _ if !matches!(c.what, What::Symbol(_) | What::Character(_)) => true,
                        Mode::Math => !text,
                        Mode::Text => text,
                        Mode::Both => true,
                    };
                    if !used {
                        continue;
                    }
                    if let Some(before) = seen.insert((space(c), name, text), c.package) {
                        assert_eq!(
                            c.replaces,
                            Some(before),
                            "{name} ({}) is defined twice",
                            space(c)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_signature_reads_and_every_symbol_has_a_character() {
        for c in all() {
            assert!(!c.names.is_empty());
            for (signature, what) in c.forms() {
                let parsed = args::parse(signature);
                assert!(parsed.is_ok(), "{}: {parsed:?}", c.names[0]);
                for a in parsed.unwrap() {
                    if let Some(kind) = a.kind {
                        assert!(
                            args::is_slot_kind(kind),
                            "{}: slot kind {kind:?}",
                            c.names[0]
                        );
                    }
                }
                if let What::Forms(_) = what {
                    panic!("{}: forms in forms", c.names[0]);
                }
            }
            if let What::Symbol(s) | What::Character(s) = c.what {
                assert!(s.char.is_some(), "{} has no character", c.names[0]);
            }
        }
    }

    #[test]
    fn every_definition_and_reading_uses_known_commands() {
        for c in all() {
            for (signature, what) in c.forms() {
                if !matches!(what, What::Defined(_) | What::Read(_)) {
                    continue;
                }
                let required = args::parse(signature)
                    .unwrap()
                    .iter()
                    .filter(|a| a.letter == "m")
                    .count();
                let source = format!("\\{}{}", c.names[0], "{x}".repeat(required));
                let options = crate::parse::ParseOptions::default();
                let (_, errors) = crate::parse::parse_for_layout_with_errors(&source, &options);
                assert!(
                    errors.iter().all(|e| e.code != "unknown-command"),
                    "{source}: {errors:?}"
                );
            }
        }
    }

    #[test]
    fn every_definition_has_the_arguments_of_its_body() {
        for c in all() {
            for (signature, what) in c.forms() {
                let What::Defined(d) = what else { continue };
                let a = args::parse(signature).unwrap();
                if d.xparse {
                    // every `#n` is an argument of the signature
                    let highest = (1..=9)
                        .filter(|n| {
                            d.body.contains(&format!("#{n}")) || d.body.contains(&format!("#+{n}"))
                        })
                        .max()
                        .unwrap_or(0);
                    assert!(highest <= a.len(), "{}: {:?}", c.names[0], d.body);
                    continue;
                }
                // macro arguments: `m`, and a last `g` when the body without it is given
                for (i, arg) in a.iter().enumerate() {
                    let last_g = i + 1 == a.len() && d.without_last.is_some();
                    assert!(
                        arg.letter == if last_g { "g" } else { "m" },
                        "{}: {signature:?}",
                        c.names[0]
                    );
                }
                let highest = (1..=9)
                    .filter(|n| d.body.contains(&format!("#{n}")))
                    .max()
                    .unwrap_or(0);
                assert_eq!(highest, a.len(), "{}: {:?}", c.names[0], d.body);
            }
        }
    }
}
