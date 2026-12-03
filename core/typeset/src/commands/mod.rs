//! The command table: one entry per LaTeX command, character or environment, one file per package (docs/COMMANDS.md).
//! An entry holds data and parameters; the code that reads and lays out each kind stays in parse/ and layout/.
//!
//! So far the table holds the symbols (commands and characters of one code point), the structures (commands with
//! arguments, switches) and the environments; the parser's registry reads them from here (parse::registry). Macros
//! and package commands follow.
//!
//! The table is built in a fixed package order, as a preamble loads packages. A name is unique among the entries of
//! its kind and mode (commands, characters, environments), unless the later entry says `replaces`.

pub mod args;
pub mod kinds;

mod amsmath;
mod amssymb;
mod bm;
mod cancel;
mod esint;
mod input;
mod latex;
mod mathrsfs;
mod mathtools;
mod mhchem;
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

pub use kinds::{Environment, Rows, Structure};

/// One command (or character, or environment) and everything TexType knows about it.
#[derive(Clone, Copy, Debug)]
pub struct Command {
    /// without the backslash; [0] is the name TexType writes and looks recorded data up by, the rest are aliases
    pub names: &'static [&'static str],
    pub package: Package,
    pub mode: Mode,
    /// the arguments, as xparse letters: `m` required, `o` optional, each with a slot kind after `:` (`m:colspec`,
    /// `o:position`, `m:text`); see args.rs. A structure that reads its own arguments keeps the parameters it
    /// was registered with.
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
}

/// A symbol: its class and code point. Laid out from the profile's recorded meaning of names[0].
#[derive(Clone, Copy, Debug)]
pub struct Symbol {
    pub class: Class,
    pub char: Option<char>,
    /// LaTeX drawn when the profile has no recording of the name
    pub fallback: Option<&'static str>,
    /// drawn from the AMS symbol fonts in the editor
    pub ams: bool,
    /// when several entries have this character, the one a typed character is read as (else the first)
    pub preferred: bool,
    /// only how the character is written back: the name itself reads as a structure (`\~`, text `\!`)
    pub write_only: bool,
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

/// LaTeX -> MathML of an entry (phase 2).
#[derive(Clone, Copy, Debug)]
pub enum MathMl {}

/// Word's own form of an entry (phase 3).
#[derive(Clone, Copy, Debug)]
pub enum Word {}

/// A row of the editor's catalogue (when the editor reads the table).
#[derive(Clone, Copy, Debug)]
pub enum Editor {}

/// Every entry, in table order.
pub fn all() -> impl Iterator<Item = &'static Command> {
    [
        latex::COMMANDS,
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
        siunitx::COMMANDS,
        mhchem::COMMANDS,
        tensor::COMMANDS,
        unicode_math::COMMANDS,
        texvc::COMMANDS,
        input::COMMANDS,
        own::COMMANDS,
    ]
    .into_iter()
    .flatten()
}

/// The structure entry of a command name (without the backslash).
pub fn structure_of(name: &str) -> Option<&'static Command> {
    static INDEX: OnceLock<HashMap<&'static str, &'static Command>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for c in all() {
                if let What::Structure(_) = c.what {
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
    }
}

const fn symbol_of(class: Class, char: char) -> Symbol {
    Symbol {
        class,
        char: Some(char),
        fallback: None,
        ams: false,
        preferred: false,
        write_only: false,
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

    /// The same symbol, only for writing its character back.
    pub const fn write_only(mut self) -> Command {
        if let What::Symbol(s) = &mut self.what {
            s.write_only = true;
        }
        self
    }

    /// The same symbol, read for its typed character before the others of the character.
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
            What::Symbol(_) | What::Structure(_) => "command",
            What::Character(_) => "character",
            What::Environment(_) => "environment",
        }
    }

    #[test]
    fn names_are_unique_but_where_an_entry_replaces_another() {
        let mut seen: HashMap<(&str, &str, bool), Package> = HashMap::new();
        for c in all() {
            if let What::Symbol(s) = c.what {
                if s.write_only {
                    continue;
                }
            }
            for &name in c.names {
                for text in [false, true] {
                    // a structure takes its name in both modes: the registry finds it first, and in a mode it
                    // does not work in the name means nothing
                    let used = match c.mode {
                        _ if matches!(c.what, What::Structure(_)) => true,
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
            assert!(
                args::parse(c.args).is_ok(),
                "{}: {:?}",
                c.names[0],
                args::parse(c.args)
            );
            if let What::Symbol(s) | What::Character(s) = c.what {
                assert!(s.char.is_some(), "{} has no character", c.names[0]);
            }
        }
    }
}
