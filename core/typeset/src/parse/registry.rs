//! The command registry: symbols, functions and environments, and their lookup (getDefinition, charToLatex).
//! Ported from ui/kernel/src/kernel/latex-commands/definitions-utils.ts and latex-commands/types.ts.
//!
//! Symbols and environments are read from the command table (crate::commands). The functions' definitions files
//! (commands/*.rs) register into the same Registry, built once in the order the TypeScript modules registered (a
//! later definition of a name replaces an earlier one).

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use super::atom::{AtomId, Tree};
use super::atoms::macro_atom::ArgumentWriter;
use super::context::Context;
use super::js::len16;
use super::parser::Parser;
use super::serialize::ToLatexOptions;
use super::types::{Args, Argument, AtomType, Dimension, Param, ParseMode, Style};
use super::unicode::UNICODE_TO_LATEX;
use crate::commands::{self, args, Class, Command, Environment, Mode, Rows, What};

/// What createAtom receives (core/types.ts CreateAtomOptions).
#[derive(Clone, Debug)]
pub struct CreateAtomOptions {
    pub command: String,
    pub args: Args,
    pub style: Style,
    pub mode: ParseMode,
}

impl CreateAtomOptions {
    /// The argument `i`, if given.
    pub fn arg(&self, i: usize) -> Option<&Argument> {
        self.args.get(i).and_then(Option::as_ref)
    }
}

pub type ParseFn = Arc<dyn Fn(&mut Parser) -> Args + Send + Sync>;
pub type CreateAtomFn = Arc<dyn Fn(&mut Parser, CreateAtomOptions) -> AtomId + Send + Sync>;
pub type ApplyStyleFn =
    Arc<dyn Fn(&Style, &str, &[Option<Argument>], &Context) -> Style + Send + Sync>;
pub type ApplyStyleToArgumentFn = Arc<dyn Fn(&mut Tree, Vec<AtomId>) -> Vec<AtomId> + Send + Sync>;
pub type SerializeFn = Arc<dyn Fn(&Tree, AtomId, &ToLatexOptions) -> String + Send + Sync>;

/// What an environment's createAtom receives.
#[derive(Clone, Debug)]
pub struct EnvironmentInput {
    pub name: String,
    /// rows of cells of atoms
    pub array: Vec<Vec<Vec<AtomId>>>,
    pub row_gaps: Vec<Dimension>,
    pub args: Args,
    pub max_matrix_cols: usize,
}

/// A package command reader (kernel-packages.ts scanKernelPackageCommand): at the parser's index (just after
/// `command`), the command's MacroAtom and the index after its arguments, or None (the index unchanged).
pub type PackageScanner = fn(&mut Parser, command: &str) -> Option<(AtomId, usize)>;

/// A symbol: a command (or character) of one code point.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolDef {
    pub type_: AtomType,
    pub codepoint: u32,
    pub variant: Option<&'static str>,
}

/// A function: a command with arguments, or one that changes the style or mode (LatexCommandDefinition).
#[derive(Clone, Default)]
pub struct FunctionDef {
    pub params: Vec<Param>,
    pub infix: bool,
    pub is_function: bool,
    pub if_mode: Option<ParseMode>,
    pub apply_mode: Option<ParseMode>,
    pub parse: Option<ParseFn>,
    pub create_atom: Option<CreateAtomFn>,
    pub apply_style: Option<ApplyStyleFn>,
    pub apply_style_to_argument: Option<ApplyStyleToArgumentFn>,
    pub serialize: Option<SerializeFn>,
}

impl std::fmt::Debug for FunctionDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FunctionDef")
            .field("params", &self.params)
            .field("infix", &self.infix)
            .finish()
    }
}

/// The options of defineFunction, as a builder: `Function::new().create_atom(|p, o| ...)`.
#[derive(Clone, Default)]
pub struct Function(FunctionDef);

impl Function {
    pub fn new() -> Function {
        Function::default()
    }
    pub fn if_mode(mut self, mode: ParseMode) -> Self {
        self.0.if_mode = Some(mode);
        self
    }
    pub fn apply_mode(mut self, mode: ParseMode) -> Self {
        self.0.apply_mode = Some(mode);
        self
    }
    pub fn infix(mut self) -> Self {
        self.0.infix = true;
        self
    }
    pub fn is_function(mut self) -> Self {
        self.0.is_function = true;
        self
    }
    pub fn parse(mut self, f: impl Fn(&mut Parser) -> Args + Send + Sync + 'static) -> Self {
        self.0.parse = Some(Arc::new(f));
        self
    }
    pub fn create_atom(
        mut self,
        f: impl Fn(&mut Parser, CreateAtomOptions) -> AtomId + Send + Sync + 'static,
    ) -> Self {
        self.0.create_atom = Some(Arc::new(f));
        self
    }
    pub fn apply_style(
        mut self,
        f: impl Fn(&Style, &str, &[Option<Argument>], &Context) -> Style + Send + Sync + 'static,
    ) -> Self {
        self.0.apply_style = Some(Arc::new(f));
        self
    }
    pub fn apply_style_to_argument(
        mut self,
        f: impl Fn(&mut Tree, Vec<AtomId>) -> Vec<AtomId> + Send + Sync + 'static,
    ) -> Self {
        self.0.apply_style_to_argument = Some(Arc::new(f));
        self
    }
    pub fn serialize(
        mut self,
        f: impl Fn(&Tree, AtomId, &ToLatexOptions) -> String + Send + Sync + 'static,
    ) -> Self {
        self.0.serialize = Some(Arc::new(f));
        self
    }
}

/// An environment (EnvironmentDefinition): its table entry and the parameters read after `\begin{name}`.
#[derive(Clone, Debug)]
pub struct EnvironmentDef {
    /// `&` and `\\` separate its cells
    pub tabular: bool,
    pub root_only: bool,
    pub params: Vec<Param>,
    pub env: &'static Environment,
}

/// What getDefinition finds.
#[derive(Clone)]
pub enum Definition {
    /// a symbol; `command` is set when a Unicode character stands for the symbol's command
    Symbol {
        def: SymbolDef,
        command: Option<String>,
    },
    Function {
        def: Arc<FunctionDef>,
        command: Option<String>,
    },
    /// a Unicode character standing for a command that has no definition
    Bare { command: String },
}

impl Definition {
    pub fn command(&self) -> Option<&str> {
        match self {
            Definition::Symbol { command, .. } | Definition::Function { command, .. } => {
                command.as_deref()
            }
            Definition::Bare { command } => Some(command),
        }
    }
}

/// The registry of symbols, functions, environments and package commands.
#[derive(Default)]
pub struct Registry {
    pub functions: HashMap<String, Arc<FunctionDef>>,
    /// math mode: `\name` of a symbol command, the character itself of a character
    pub symbols: HashMap<String, SymbolDef>,
    /// the LaTeX of a typed character in math mode
    reverse_symbols: HashMap<u32, String>,
    /// text mode: the symbols and their code points
    text_symbols: HashMap<String, u32>,
    /// the LaTeX of a character in text mode
    text_reverse: HashMap<u32, String>,
    pub environments: HashMap<String, Arc<EnvironmentDef>>,
    /// set by the package commands (kernel-packages.ts)
    pub package_scanner: Option<PackageScanner>,
    pub argument_writers: HashMap<String, ArgumentWriter>,
}

/// The parameters of a template: `[...]` optional, `{...}` required; `:type` after an optional name.
pub fn parse_parameter_template(template: &str) -> Vec<Param> {
    fn arg_type(t: &str) -> String {
        match t.find(':') {
            Some(i) => {
                let rest = &t[i + 1..];
                let end = rest.find('=').unwrap_or(rest.len());
                if end == 0 {
                    "auto".into()
                } else {
                    super::js::trim(&rest[..end]).to_string()
                }
            }
            None => "auto".into(),
        }
    }
    let mut result = Vec::new();
    if template.is_empty() {
        return result;
    }
    let parts: Vec<&str> = template.split(']').collect();
    if parts[0].starts_with('[') {
        result.push(Param {
            is_optional: true,
            kind: arg_type(&parts[0][1..]),
        });
        for p in &parts[1..] {
            result.extend(parse_parameter_template(p));
        }
    } else {
        let parts: Vec<&str> = template.split('}').collect();
        if parts[0].starts_with('{') {
            result.push(Param {
                is_optional: false,
                kind: arg_type(&parts[0][1..]),
            });
            for p in &parts[1..] {
                result.extend(parse_parameter_template(p));
            }
        }
    }
    result
}

fn atom_type(class: Class) -> AtomType {
    match class {
        Class::Ord => AtomType::Mord,
        Class::Op => AtomType::Mop,
        Class::Bin => AtomType::Mbin,
        Class::Rel => AtomType::Mrel,
        Class::Open => AtomType::Mopen,
        Class::Close => AtomType::Mclose,
        Class::Punct => AtomType::Mpunct,
        Class::Inner => AtomType::Minner,
        Class::Space => AtomType::Space,
    }
}

/// How a symbol is written: `\name` for a command, the character itself for a character.
fn symbol_key(c: &Command, name: &str) -> String {
    match c.what {
        What::Character(_) => name.to_string(),
        _ => format!("\\{name}"),
    }
}

/// The parameters of a signature (crate::commands::args): `o` optional, `m` required, the slot kind or "auto".
pub fn signature_params(signature: &str) -> Vec<Param> {
    args::parse(signature)
        .unwrap_or_else(|e| panic!("signature {signature:?}: {e}"))
        .into_iter()
        .map(|a| Param {
            is_optional: a.optional,
            kind: a.kind.unwrap_or("auto").to_string(),
        })
        .collect()
}

impl Registry {
    /// The registry of the command table's symbols and environments (the functions are added by their files).
    pub fn new() -> Registry {
        let mut r = Registry::default();
        // the characters the parser expands keep their LaTeX (a later one for a character wins)
        for &(cp, latex) in UNICODE_TO_LATEX {
            r.reverse_symbols.insert(cp, latex.to_string());
        }
        // a typed character is read as the preferred entry of its character, else as the first
        for c in commands::all() {
            if let What::Symbol(s) | What::Character(s) = &c.what {
                if s.preferred && c.mode != Mode::Text {
                    let codepoint = s.char.map_or(0, u32::from);
                    let key = symbol_key(c, c.names[0]);
                    r.reverse_symbols.entry(codepoint).or_insert(key);
                }
            }
        }
        for c in commands::all() {
            r.add(c);
        }
        r
    }

    /// Index one entry of the command table.
    fn add(&mut self, c: &'static Command) {
        match &c.what {
            What::Symbol(s) | What::Character(s) => {
                let codepoint = s.char.map_or(0, u32::from);
                for name in c.names {
                    let key = symbol_key(c, name);
                    if c.mode != Mode::Text {
                        self.symbols.insert(
                            key.clone(),
                            SymbolDef {
                                type_: atom_type(s.class),
                                codepoint,
                                variant: s.ams.then_some("ams"),
                            },
                        );
                        self.reverse_symbols
                            .entry(codepoint)
                            .or_insert_with(|| key.clone());
                    }
                    if c.mode != Mode::Math {
                        self.text_symbols.entry(key.clone()).or_insert(codepoint);
                        self.text_reverse.entry(codepoint).or_insert(key);
                    }
                }
            }
            What::Environment(env) => {
                let def = Arc::new(EnvironmentDef {
                    tabular: !matches!(env.rows, Rows::One { .. }),
                    root_only: env.root_only,
                    params: signature_params(c.args),
                    env,
                });
                for name in c.names {
                    self.environments.insert(name.to_string(), def.clone());
                }
            }
        }
    }

    /// defineFunction: the names without their backslash, the parameter template ('{}', '[string]{auto}'...).
    pub fn define_function(&mut self, names: &[&str], parameters: &str, f: Function) {
        let mut def = f.0;
        def.params = parse_parameter_template(parameters);
        let def = Arc::new(def);
        for name in names {
            self.functions.insert(format!("\\{name}"), def.clone());
        }
    }

    /// macroArgumentWriters of macro.ts: how an edited argument of a package command is written back, by kind.
    pub fn define_argument_writer(&mut self, kind: &str, writer: ArgumentWriter) {
        self.argument_writers.insert(kind.to_string(), writer);
    }

    pub fn argument_writer(&self, kind: &str) -> Option<ArgumentWriter> {
        self.argument_writers.get(kind).copied()
    }

    pub fn environment(&self, name: &str) -> Option<Arc<EnvironmentDef>> {
        self.environments.get(name).cloned()
    }

    /// getDefinition
    pub fn get_definition(&self, token: &str, mode: ParseMode) -> Option<Definition> {
        if token.is_empty() {
            return None;
        }
        if token.starts_with('\\') {
            if let Some(f) = self.functions.get(token) {
                if f.if_mode.is_none_or(|m| m == mode) {
                    return Some(Definition::Function {
                        def: f.clone(),
                        command: None,
                    });
                }
                return None;
            }
            if mode == ParseMode::Math {
                return self.symbols.get(token).map(|s| Definition::Symbol {
                    def: s.clone(),
                    command: None,
                });
            }
            return self.text_symbols.get(token).map(|&cp| Definition::Symbol {
                def: SymbolDef {
                    type_: AtomType::Mord,
                    codepoint: cp,
                    variant: None,
                },
                command: None,
            });
        }
        if mode == ParseMode::Math {
            if let Some(s) = self.symbols.get(token) {
                return Some(Definition::Symbol {
                    def: s.clone(),
                    command: None,
                });
            }
            if len16(token) == 1 {
                let command =
                    self.char_to_latex(ParseMode::Math, token.chars().next().map(|c| c as u32));
                if command.starts_with('\\') {
                    return Some(match self.get_definition(&command, ParseMode::Math) {
                        Some(Definition::Symbol { def, .. }) => Definition::Symbol {
                            def,
                            command: Some(command),
                        },
                        Some(Definition::Function { def, .. }) => Definition::Function {
                            def,
                            command: Some(command),
                        },
                        _ => Definition::Bare { command },
                    });
                }
            }
            return None;
        }
        if let Some(&cp) = self.text_symbols.get(token) {
            return Some(Definition::Symbol {
                def: SymbolDef {
                    type_: AtomType::Mord,
                    codepoint: cp,
                    variant: None,
                },
                command: None,
            });
        }
        if mode == ParseMode::Text {
            let cp = token.chars().next().map_or(0, |c| c as u32);
            return Some(Definition::Symbol {
                def: SymbolDef {
                    type_: AtomType::Mord,
                    codepoint: cp,
                    variant: None,
                },
                command: None,
            });
        }
        None
    }

    /// charToLatex: the LaTeX of a code point in a mode.
    pub fn char_to_latex(&self, mode: ParseMode, codepoint: Option<u32>) -> String {
        let Some(cp) = codepoint else {
            return String::new();
        };
        let ch = || char::from_u32(cp).map(String::from).unwrap_or_default();
        if mode == ParseMode::Math {
            if let Some(s) = self.reverse_symbols.get(&cp).filter(|s| !s.is_empty()) {
                return s.clone();
            }
        }
        if mode == ParseMode::Text {
            if cp == 0x5b || cp == 0x5d {
                return ch();
            }
            if let Some(k) = self.text_reverse.get(&cp) {
                return k.clone();
            }
            return ch();
        }
        ch()
    }
}

/// The registry, built on first use from the command table and every definitions file (commands::register_all).
pub fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut r = Registry::new();
        super::commands::register_all(&mut r);
        r
    })
}

/// getDefinition on the registry.
pub fn get_definition(token: &str, mode: ParseMode) -> Option<Definition> {
    registry().get_definition(token, mode)
}

/// charToLatex on the registry.
pub fn char_to_latex(mode: ParseMode, codepoint: Option<u32>) -> String {
    registry().char_to_latex(mode, codepoint)
}

/// parseArgAsString: the values of simple atoms as a string ('' if one has no value).
pub fn parse_arg_as_string(tree: &Tree, atoms: &[AtomId]) -> String {
    let mut result = String::new();
    for &a in atoms {
        match &tree.atom(a).value {
            Some(v) => result += v,
            None => return String::new(),
        }
    }
    result
}
