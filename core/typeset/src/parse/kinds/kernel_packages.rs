//! Commands of physics.sty (1.3), braket.sty, bbm.sty and siunitx (v3) whose arguments are optional, delimited
//! or variable (xparse), read as the packages read them. Each becomes a MacroAtom: its expansion follows the
//! package's definition (the .sty code is quoted at each reading), its arguments are the slots the user edits,
//! and its source is saved as written. Ported from ui/kernel/src/kernel/latex-commands/kernel-packages.ts.
//!
//! The parser asks here first for every command in math mode (Parser::scan_macro): a command whose entry has
//! package readings (crate::commands::Reading) is read with the first that matches; a form that is not the
//! package's (`\cos x`, a plain LaTeX meaning) is left to the parser.

use std::sync::OnceLock;

use regex::Regex;

use super::kernel_packages_physics as physics;
use super::kernel_siunitx as siunitx;
use super::kernel_xparse::{Cursor, XArgs};
use crate::commands::Reading;
use crate::parse::atom::AtomId;
use crate::parse::atoms::{new_macro, MacroOptions};
use crate::parse::js::trim;
use crate::parse::parser::Parser;
use crate::parse::tokenizer::tokens_to_string;

/// A package reading at the cursor: the command's expansion, or None when the input is not its form.
fn read(reading: &Reading, c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    siunitx::read(reading, c, a).or_else(|| physics::read(reading, c, a))
}

/// scanKernelPackageCommand: a package command at the parser's index (just after its name), as a MacroAtom and
/// the index after its arguments; None when the command has no package reading or its input is no form of one.
pub fn scan_package_command(p: &mut Parser, command: &str) -> Option<(AtomId, usize)> {
    let bare = command.get(1..).unwrap_or("");
    let name = bare.trim_end_matches('*');
    let index = p.index;
    let (body, end, args, source) = {
        let tokens = p.tokens();
        // the first reading whose form the input is
        let (body, cursor, args) =
            crate::commands::readings_of(name).find_map(|(_, reading)| {
                let mut cursor = Cursor {
                    tokens,
                    index,
                    stars: bare.len() - name.len(),
                };
                let mut args = XArgs::default();
                let body = read(reading, &mut cursor, &mut args)?;
                Some((body, cursor, args))
            })?;
        // a star the command does not take is not its form
        if cursor.stars != 0 {
            return None;
        }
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
pub(super) fn write_matrix(latex: &str, kind: &str) -> String {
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
pub(super) fn write_text(latex: &str, _kind: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reading_reads_a_command_without_arguments() {
        let tokens: Vec<String> = Vec::new();
        for c in crate::commands::all() {
            for (_, what) in c.forms() {
                let crate::commands::What::Read(reading) = what else {
                    continue;
                };
                let mut cursor = Cursor {
                    tokens: &tokens,
                    index: 0,
                    stars: 0,
                };
                // the readings that need their argument to tell their form
                let latex_defines = matches!(
                    reading,
                    Reading::Trig {
                        latex_defines: true,
                        ..
                    } | Reading::NumberUnit { strict: true }
                        | Reading::Bars(_)
                        | Reading::BraketBar
                );
                assert_eq!(
                    read(reading, &mut cursor, &mut XArgs::default()).is_some(),
                    !latex_defines,
                    "{}",
                    c.names[0]
                );
            }
        }
    }

    #[test]
    fn a_matrix_whose_argument_is_a_bracket_is_read_to_its_end() {
        // `[` as the matrix's content starts a column specification that runs past the group's end; the matrix
        // then ends at the brace that closes its group, as any unclosed environment (it used to read forever)
        let (sent, received) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for name in ["sbmqty", "pmqty", "spmqty", "svmqty", "smqty", "mqty"] {
                for form in ["[x]{a}{b}{c}", "[t]{a}{b}", "[^a]{T}{^b}", "[r]{1}{2}"] {
                    let source = format!("\\{name}{form}");
                    let tree = crate::parse::parse_for_layout(
                        &source,
                        &crate::parse::ParseOptions::default(),
                    );
                    let latex = crate::parse::serialize::body_to_latex(
                        &tree,
                        tree.root,
                        &crate::parse::serialize::ToLatexOptions::new("math"),
                    );
                    sent.send((source, latex)).unwrap();
                }
            }
        });
        for _ in 0..24 {
            let (source, latex) = received
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("the parse ends");
            assert!(
                latex.starts_with(&source[..source.find('[').unwrap()]),
                "{source}: {latex}"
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
