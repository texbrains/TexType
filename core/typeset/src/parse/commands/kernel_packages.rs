//! Commands of physics.sty (1.3), braket.sty, bbm.sty and siunitx (v3) whose arguments are optional, delimited
//! or variable (xparse), read as the packages read them. Each becomes a MacroAtom: its expansion follows the
//! package's definition (the .sty code is quoted at each command), its arguments are the slots the user edits,
//! and its source is saved as written. Ported from ui/kernel/src/kernel/latex-commands/kernel-packages.ts.
//!
//! The parser asks here first for every command in math mode (Parser::scan_macro through
//! Registry::package_scanner): a command of crate::expand::package_commands() is read here; a form that is not
//! the package's (`\cos x`, a plain LaTeX meaning) is left to the parser.

use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;

use super::kernel_packages_physics as physics;
use super::kernel_siunitx as siunitx;
use super::kernel_xparse::{Cursor, XArgs};
use crate::parse::atom::AtomId;
use crate::parse::atoms::{new_macro, MacroOptions};
use crate::parse::js::trim;
use crate::parse::parser::Parser;
use crate::parse::registry::Registry;
use crate::parse::tokenizer::tokens_to_string;

/// The package command `name` read at the cursor: its expansion; None when the input is not its form (the
/// outer None: `name` is no package command).
fn read(name: &str, c: &mut Cursor, a: &mut XArgs) -> Option<Option<String>> {
    // \qty: siunitx's when its form is, else physics' \quantity
    if name == "qty" && !siunitx::is_quantity(c) {
        return Some(Some(physics::quantity(c, a)));
    }
    if let Some(body) = siunitx::read(name, c, a) {
        return Some(Some(body));
    }
    physics::read(name, c, a)
}

/// The names of the package commands.
fn names() -> &'static HashSet<&'static str> {
    static NAMES: OnceLock<HashSet<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| crate::expand::package_commands().iter().copied().collect())
}

/// scanKernelPackageCommand: a package command at the parser's index (just after its name), as a MacroAtom and
/// the index after its arguments; None when the command is not one of them or its input is not the package's
/// form.
fn scan_package_command(p: &mut Parser, command: &str) -> Option<(AtomId, usize)> {
    let bare = command.get(1..).unwrap_or("");
    let name = bare.trim_end_matches('*');
    if !names().contains(name) {
        return None;
    }
    let index = p.index;
    let (body, end, args, source) = {
        let tokens = p.tokens();
        let mut cursor = Cursor {
            tokens,
            index,
            stars: bare.len() - name.len(),
        };
        let mut args = XArgs::default();
        let body = read(name, &mut cursor, &mut args)?;
        // a star the command does not take is not its form
        let body = body.filter(|_| cursor.stars == 0)?;
        let source = if cursor.index == index {
            None
        } else {
            Some(tokens_to_string(&tokens[index..cursor.index]))
        };
        (body, cursor.index, args, source)
    };
    let style = p.style();
    let atoms = p.parse_nested(&body);
    let count = args.sources.len();
    let atom = new_macro(
        &mut p.tree,
        command,
        MacroOptions {
            args: source,
            argument_count: Some(count),
            argument_template: Some(args.template),
            argument_sources: Some(args.sources),
            argument_kinds: Some(args.kinds),
            body: atoms,
            style,
            expand: Some(false),
            capture_selection: Some(count == 0),
            ..Default::default()
        },
    );
    Some((atom, end))
}

/// An edited matrix slot: the environment's content; anything typed beside the matrix in its slot joins its
/// first or last cell.
fn write_matrix(latex: &str, kind: &str) -> String {
    let environment = kind.get("matrix:".len()..).unwrap_or("");
    let begin = format!("\\begin{{{environment}}}");
    let end = format!("\\end{{{environment}}}");
    let (Some(open), Some(close)) = (latex.find(&begin), latex.rfind(&end)) else {
        return latex.to_string();
    };
    if close < open {
        return latex.to_string();
    }
    let inner = latex.get(open + begin.len()..close).unwrap_or("");
    format!(
        "{}{inner}{}",
        trim(&latex[..open]),
        trim(&latex[close + end.len()..])
    )
}

/// An edited text slot: the text of its \text groups (what was typed beside one, at its edge, joins the text).
fn write_text(latex: &str, _kind: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(&format!(
            r"\\text{}*\{{((?:[^{{}}]|\{{[^{{}}]*\}})*)\}}",
            super::kernel_xparse::JS_SPACE
        ))
        .expect("text pattern")
    });
    trim(&re.replace_all(latex, "${1}")).to_string()
}

/// Set the package scanner and the writers of edited package-command arguments (kernel-packages.ts with the
/// siunitx writers it imports).
pub fn register(r: &mut Registry) {
    siunitx::register(r);
    r.define_argument_writer("matrix", write_matrix);
    r.define_argument_writer("text", write_text);
    r.package_scanner = Some(scan_package_command);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_package_command_has_a_reading() {
        for name in crate::expand::package_commands() {
            let tokens: Vec<String> = Vec::new();
            let mut c = Cursor {
                tokens: &tokens,
                index: 0,
                stars: 0,
            };
            assert!(
                read(name, &mut c, &mut XArgs::default()).is_some(),
                "{name} has no reading"
            );
        }
    }

    #[test]
    fn edited_slots_are_written_back() {
        assert_eq!(
            write_matrix("x \\begin{pmatrix}a&b\\end{pmatrix} y", "matrix:pmatrix"),
            "xa&by"
        );
        assert_eq!(write_text(" \\text{if }x", "text"), "if x");
    }
}
