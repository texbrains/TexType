//! LaTeX read into a tree of atoms (the formula model): tokenizer, parser, the atom kinds and the command
//! definitions, ported from the kernel's MathLive-derived parser (ui/kernel/src/kernel/core, atoms,
//! latex-commands). In and out: LaTeX source -> atom tree.
//!
//! - `parse_for_layout` reads a formula as the app reads it for layout (mathlive-ssr.ts parseForLayout);
//! - the tree is an arena (`Tree`, `AtomId`); `Tree::to_json` is the original's Atom.toJson;
//! - commands, symbols and environments are entries of the command table (crate::commands), indexed in a
//!   `Registry`; `kinds/` builds the atoms of the table's structures.

pub mod atom;
pub mod atoms;
pub mod color;
pub mod context;
pub mod delimiters;
pub mod grapheme;
pub mod js;
pub mod json;
pub mod kinds;
pub mod macros;
pub mod modes;
pub mod parser;
pub mod registers;
pub mod registry;
pub mod serialize;
pub mod tokenizer;
pub mod types;
pub mod unicode;

use std::collections::HashMap;
use std::rc::Rc;

pub use atom::{arg_atoms, Atom, AtomId, AtomKind, AtomOptions, Tree};
pub use context::Context;
pub use json::to_json;
pub use parser::{parse_latex, ParseLatexOptions, Parser};
pub use registry::{registry, Registry};
pub use types::{
    Argument, AtomType, Branch, BranchName, MathstyleName, ParseMode, RegisterValue, Style,
};

/// How a formula is set: display math, inline math or text (LayoutOptions.defaultMode).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DefaultMode {
    #[default]
    Math,
    InlineMath,
    Text,
}

impl DefaultMode {
    pub fn parse(s: &str) -> Option<DefaultMode> {
        match s {
            "math" => Some(DefaultMode::Math),
            "inline-math" => Some(DefaultMode::InlineMath),
            "text" => Some(DefaultMode::Text),
            _ => None,
        }
    }
}

/// The options of parse_for_layout (the parsing part of LayoutOptions).
#[derive(Clone, Debug, Default)]
pub struct ParseOptions {
    pub default_mode: DefaultMode,
    /// 'auto', 'tex', 'french', 'iso' or 'upright'
    pub letter_shape_style: Option<String>,
    /// user macros (name without backslash -> definition); given, they replace the table's defined commands
    pub macros: Option<HashMap<String, String>>,
    pub registers: Option<HashMap<String, RegisterValue>>,
}

/// Read a formula as the app reads it for layout (mathlive-ssr.ts parseForLayout): the root atom's body is the
/// formula. The math style is display for `Math`, text otherwise.
pub fn parse_for_layout(text: &str, options: &ParseOptions) -> Tree {
    parse_for_layout_with_errors(text, options).0
}

/// parse_for_layout, with the errors the parser met (an mhchem argument with no TeX has the code "mhchem").
pub fn parse_for_layout_with_errors(
    text: &str,
    options: &ParseOptions,
) -> (Tree, Vec<types::LatexSyntaxError>) {
    let mut context = Context::default_context();
    if let Some(l) = options
        .letter_shape_style
        .as_ref()
        .filter(|l| !l.is_empty() && *l != "auto")
    {
        context.letter_shape_style = l.clone();
    }
    if let Some(m) = &options.macros {
        context.macros = Some(Rc::new(macros::normalize_macro_dictionary(m)));
    }
    if let Some(r) = &options.registers {
        let mut regs = context.registers.borrow().clone();
        for (k, v) in r {
            regs.insert(k.clone(), v.clone());
        }
        context.registers = Rc::new(std::cell::RefCell::new(regs));
    }
    let (parse_mode, mathstyle) = match options.default_mode {
        DefaultMode::Math => (ParseMode::Math, MathstyleName::Display),
        DefaultMode::InlineMath => (ParseMode::Math, MathstyleName::Text),
        DefaultMode::Text => (ParseMode::Text, MathstyleName::Text),
    };
    let (mut tree, body, errors) = parser::parse_latex_with_errors(
        Tree::new(),
        text,
        ParseLatexOptions {
            context: Some(context),
            parse_mode,
            args: None,
            mathstyle,
            style: Style::new(),
        },
    );
    let root = tree.new_atom(AtomOptions {
        type_: Some(AtomType::Root),
        mode: Some(parse_mode),
        body: Some(body),
        ..Default::default()
    });
    tree.root = root;
    (tree, errors)
}
