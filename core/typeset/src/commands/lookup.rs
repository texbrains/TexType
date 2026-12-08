//! Finding the entries of the command table: by name, by character, by kind.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::kinds::{self, Environment, Structure};
use super::{all, Class, Command, Defined, Draw, Mode, Symbol, What};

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
    static CHARS: OnceLock<HashSet<char>> = OnceLock::new();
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
