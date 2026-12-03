//! What TexType writes back reads back as the same formula. Every symbol and character entry, by each of its names
//! and by its typed character, in each mode it works in (text inside `\text{}`), is read, written as for an edited
//! formula (no LaTeX kept from the input) and read again. A command name reads back as the same tree; a typed
//! character (a character entry's name, a symbol's code point), whose spelling is chosen when it is written, draws
//! the same picture as its LaTeX in both profiles; and the LaTeX written reads back as itself.
use typeset::commands::{self, Mode, What};
use typeset::parse::atom::Tree;
use typeset::parse::serialize::{serialize_atoms, ToLatexOptions};
use typeset::parse::types::BranchName;
use typeset::parse::{parse_for_layout, DefaultMode, ParseOptions};
use typeset::render::{render_engine_svg, ChineseFont, EngineSvgOptions, LetterFont};

fn parse(source: &str) -> Tree {
    let options = ParseOptions {
        default_mode: DefaultMode::Math,
        ..Default::default()
    };
    parse_for_layout(source, &options)
}

/// The LaTeX of a formula as written for an edited formula (the atoms keep no LaTeX of the input).
fn write(source: &str) -> String {
    let mut tree = parse(source);
    for a in tree.atoms.iter_mut() {
        if !a.verbatim_locked {
            a.verbatim_latex = None;
        }
    }
    let body = tree.branch_atoms(tree.root, BranchName::Body);
    serialize_atoms(&tree, &body, &ToLatexOptions::new("math"))
}

/// The tree as JSON, without the LaTeX the atoms keep of their input.
fn shape(source: &str) -> serde_json::Value {
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                m.remove("verbatimLatex");
                m.values_mut().for_each(strip);
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let tree = parse(source);
    let mut v = tree.to_json(tree.root);
    strip(&mut v);
    v
}

fn picture(source: &str, letter: LetterFont) -> String {
    let options = EngineSvgOptions {
        display_mode: true,
        font_size_px: 16.0,
        color: "#000000".into(),
        id_prefix: Some("f".into()),
        letter,
        chinese: ChineseFont::System,
        spacing: None,
    };
    match render_engine_svg(source, &options) {
        Ok(s) => format!(
            "{}|{}|{}|{}|{}",
            s.body, s.left, s.right, s.ascent, s.descent
        ),
        Err(e) => format!("error {e}"),
    }
}

#[test]
fn every_symbol_reads_back_as_written() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for c in commands::all() {
        let (What::Symbol(s) | What::Character(s)) = c.what else {
            continue;
        };
        // a character entry's names are typed characters too (`"` and `''` are one character in text)
        let (names, mut typed): (Vec<String>, Vec<String>) = match c.what {
            What::Character(_) => (Vec::new(), c.names.iter().map(|n| n.to_string()).collect()),
            _ => (
                c.names.iter().map(|n| format!("\\{n}")).collect(),
                Vec::new(),
            ),
        };
        typed.extend(s.char.map(String::from));
        for math in [true, false] {
            if c.mode == if math { Mode::Text } else { Mode::Math } {
                continue;
            }
            let in_mode = |x: &String| {
                if math {
                    x.clone()
                } else {
                    format!("\\text{{{x}}}")
                }
            };
            for (source, is_name) in names
                .iter()
                .map(|n| (in_mode(n), true))
                .chain(typed.iter().map(|t| (in_mode(t), false)))
            {
                checked += 1;
                let written = write(&source);
                let problem =
                    if write(&written) != written || shape(&write(&written)) != shape(&written) {
                        "does not read back as itself"
                    } else if is_name && shape(&source) != shape(&written) {
                        "reads back as another tree"
                    } else if [LetterFont::Katex, LetterFont::Times]
                        .into_iter()
                        .any(|l| picture(&source, l) != picture(&written, l))
                    {
                        "draws another picture"
                    } else {
                        continue;
                    };
                failures.push(format!("{source:?} -> {written:?}: {problem}"));
            }
        }
    }
    assert!(checked > 1000, "{checked}");
    assert!(
        failures.is_empty(),
        "{} of {checked}:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn the_characters_of_tex_syntax_are_written_as_they_read() {
    use typeset::parse::registry::char_to_latex;
    use typeset::parse::types::ParseMode;
    // a `~` in math is TeX's tie (what a typed `~` draws); a `!` in text is the character
    assert_eq!(char_to_latex(ParseMode::Math, Some(0x7e)), "~");
    assert_eq!(char_to_latex(ParseMode::Text, Some(0x21)), "!");
    assert_eq!(write("\\text{Hi!}"), "\\text{Hi!}");
}
