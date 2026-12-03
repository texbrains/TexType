//! The command registry: symbols, functions and environments, and their lookup (getDefinition, charToLatex).
//! Ported from ui/kernel/src/kernel/latex-commands/definitions-utils.ts and latex-commands/types.ts.
//!
//! The definitions files (commands/*.rs) register into one Registry, built once in the order the TypeScript
//! modules registered (a later definition of a name replaces an earlier one; the first symbol of a code point
//! is its LaTeX).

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

pub type EnvironmentFn = Arc<dyn Fn(&mut Parser, EnvironmentInput) -> Option<AtomId> + Send + Sync>;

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

/// An environment (EnvironmentDefinition).
#[derive(Clone)]
pub struct EnvironmentDef {
    pub tabular: bool,
    pub root_only: bool,
    pub params: Vec<Param>,
    pub create_atom: EnvironmentFn,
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
    pub symbols: HashMap<String, SymbolDef>,
    reverse_symbols: HashMap<u32, String>,
    pub environments: HashMap<String, Arc<EnvironmentDef>>,
    /// set by the package commands (kernel-packages.ts)
    pub package_scanner: Option<PackageScanner>,
    pub argument_writers: HashMap<String, ArgumentWriter>,
}

/// The characters text mode knows, in the order charToLatex searches them.
pub const TEXT_SYMBOLS: &[(&str, u32)] = &[
    (" ", 0x0020),
    ("\\!", 0x0021),
    ("\\#", 0x0023),
    ("\\$", 0x0024),
    ("\\%", 0x0025),
    ("\\&", 0x0026),
    ("\\_", 0x005f),
    ("-", 0x002d),
    ("\\textunderscore", 0x005f),
    ("\\euro", 0x20ac),
    ("\\maltese", 0x2720),
    ("\\{", 0x007b),
    ("\\}", 0x007d),
    ("\\textbraceleft", 0x007b),
    ("\\textbraceright", 0x007d),
    ("\\lbrace", 0x007b),
    ("\\rbrace", 0x007d),
    ("\\lbrack", 0x005b),
    ("\\rbrack", 0x005d),
    ("\\nobreakspace", 0x00a0),
    ("\\ldots", 0x2026),
    ("\\textellipsis", 0x2026),
    ("\\backslash", 0x005c),
    ("`", 0x2018),
    ("'", 0x2019),
    ("``", 0x201c),
    ("''", 0x201d),
    ("\\degree", 0x00b0),
    ("\\textasciicircum", 0x005e),
    ("\\textasciitilde", 0x007e),
    ("\\textasteriskcentered", 0x002a),
    ("\\textbackslash", 0x005c),
    ("\\textbullet", 0x2022),
    ("\\textdollar", 0x0024),
    ("\\textsterling", 0x00a3),
    ("\\textdagger", 0x2020),
    ("\\textdaggerdbl", 0x2021),
    ("\u{2013}", 0x2013),
    ("\u{2014}", 0x2014),
    ("\u{2018}", 0x2018),
    ("\u{2019}", 0x2019),
    ("\u{201c}", 0x201c),
    ("\u{201d}", 0x201d),
    ("\"", 0x201d),
    ("\\ss", 0x00df),
    ("\\ae", 0x00e6),
    ("\\oe", 0x0153),
    ("\\AE", 0x00c6),
    ("\\OE", 0x0152),
    ("\\O", 0x00d8),
    ("\\i", 0x0131),
    ("\\j", 0x0237),
    ("\\aa", 0x00e5),
    ("\\AA", 0x00c5),
];

fn text_symbol(token: &str) -> Option<u32> {
    TEXT_SYMBOLS
        .iter()
        .find(|(k, _)| *k == token)
        .map(|(_, c)| *c)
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

fn atom_type(name: &str) -> AtomType {
    AtomType::parse(name).unwrap_or_else(|| panic!("unknown atom type {name}"))
}

fn variant_name(name: &str) -> &'static str {
    match name {
        "ams" => "ams",
        "double-struck" => "double-struck",
        "calligraphic" => "calligraphic",
        "script" => "script",
        "fraktur" => "fraktur",
        "sans-serif" => "sans-serif",
        "monospace" => "monospace",
        "normal" => "normal",
        "main" => "main",
        "math" => "math",
        other => panic!("unknown variant {other}"),
    }
}

impl Registry {
    pub fn new() -> Registry {
        let mut r = Registry::default();
        for &(cp, latex) in UNICODE_TO_LATEX {
            r.reverse_symbols.insert(cp, latex.to_string());
        }
        r
    }

    /// defineSymbol: a symbol with its type ('mord' if empty) and variant (none if empty).
    pub fn define_symbol(&mut self, symbol: &str, codepoint: u32, type_: &str, variant: &str) {
        let type_ = if type_.is_empty() {
            AtomType::Mord
        } else {
            atom_type(type_)
        };
        let variant = if variant.is_empty() {
            None
        } else {
            Some(variant_name(variant))
        };
        self.symbols.insert(
            symbol.to_string(),
            SymbolDef {
                type_,
                codepoint,
                variant,
            },
        );
        let reverse = self
            .reverse_symbols
            .get(&codepoint)
            .is_some_and(|s| !s.is_empty());
        if !reverse {
            self.reverse_symbols.insert(codepoint, symbol.to_string());
        }
    }

    /// defineSymbols with a list: (symbol, code point, type, variant), an empty type or variant taking the
    /// list's own.
    pub fn define_symbols(
        &mut self,
        symbols: &[(&str, u32, &str, &str)],
        in_type: &str,
        in_variant: &str,
    ) {
        for &(symbol, cp, t, v) in symbols {
            self.define_symbol(
                symbol,
                cp,
                if t.is_empty() { in_type } else { t },
                if v.is_empty() { in_variant } else { v },
            );
        }
    }

    /// defineSymbols with a string: each character its own symbol.
    pub fn define_symbol_chars(&mut self, chars: &str) {
        for c in chars.chars() {
            self.define_symbol(&c.to_string(), c as u32, "", "");
        }
    }

    /// defineSymbolRange
    pub fn define_symbol_range(&mut self, from: u32, to: u32) {
        for cp in from..=to {
            if let Some(c) = char::from_u32(cp) {
                self.define_symbol(&c.to_string(), cp, "", "");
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

    /// defineTabularEnvironment
    pub fn define_tabular_environment(
        &mut self,
        names: &[&str],
        parameters: &str,
        create_atom: impl Fn(&mut Parser, EnvironmentInput) -> Option<AtomId> + Send + Sync + 'static,
    ) {
        let def = Arc::new(EnvironmentDef {
            tabular: true,
            root_only: false,
            params: parse_parameter_template(parameters),
            create_atom: Arc::new(create_atom),
        });
        for name in names {
            self.environments.insert(name.to_string(), def.clone());
        }
    }

    /// defineRootEnvironment
    pub fn define_root_environment(
        &mut self,
        names: &[&str],
        create_atom: impl Fn(&mut Parser, EnvironmentInput) -> Option<AtomId> + Send + Sync + 'static,
        tabular: bool,
        parameters: &str,
    ) {
        let def = Arc::new(EnvironmentDef {
            tabular,
            root_only: true,
            params: parse_parameter_template(parameters),
            create_atom: Arc::new(create_atom),
        });
        for name in names {
            self.environments.insert(name.to_string(), def.clone());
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
            return text_symbol(token).map(|cp| Definition::Symbol {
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
        if let Some(cp) = text_symbol(token) {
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
            if let Some((k, _)) = TEXT_SYMBOLS.iter().find(|(_, c)| *c == cp) {
                return k.to_string();
            }
            return ch();
        }
        ch()
    }
}

/// The registry, built on first use from every definitions file (commands::register_all).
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
