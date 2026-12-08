//! The MathType writer against MathType's own import of every math symbol of the command table, of identifier forms
//! and of bracket pairs (testing/corpus/mathtype/symbols.jsonl, where the rows come from: its README). Each
//! character is written as MathType stores it; one MathType's import has no glyph for is refused, unless it is
//! written in one of MathType's own fonts (a long arrow as its ordinary arrow, a bracket in MathType's template).

use convert::mathtype::mtef::{self, Record};
use serde_json::Value;
use typeset::commands::{all, Mode, What};

/// Rows where the writer departs from MathType's import on purpose, with the reason.
const EDITOR_CHOICES: &[(&str, &str)] = &[(
    "<mi>Γ",
    "MathType's import puts italic capital Greek in the capital-Greek style, which is upright: the italic is lost; \
     written in the lower-case Greek style (Symbol italic), as the editor keeps it",
)];

fn rows() -> Vec<Value> {
    let path = format!(
        "{}/../../testing/corpus/mathtype/symbols.jsonl",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Every record, also those inside lines, templates, piles and matrices, in order.
fn flat(records: &[Record]) -> Vec<&Record> {
    let mut out = Vec::new();
    for record in records {
        out.push(record);
        match record {
            Record::Line(l) => out.extend(flat(&l.content)),
            Record::Template(t) => out.extend(flat(&t.content)),
            Record::Pile(p) => out.extend(flat(&p.content)),
            Record::Matrix(m) => out.extend(flat(&m.content)),
            _ => {}
        }
    }
    out
}

/// A formula's characters and templates as text: each character's style (or font and font style), MTCode and
/// font position.
fn described(records: &[Record]) -> Vec<String> {
    let all = flat(records);
    let fonts: Vec<String> = all
        .iter()
        .filter_map(|r| match r {
            Record::FontDef { name, .. } => Some(String::from_utf8_lossy(name).into_owned()),
            _ => None,
        })
        .collect();
    let styles: Vec<String> = all
        .iter()
        .filter_map(|r| match r {
            Record::FontStyleDef { font, style } => {
                let name = fonts.get(usize::from(font.value).saturating_sub(1));
                Some(format!("{}/{style}", name.map_or("?", String::as_str)))
            }
            _ => None,
        })
        .collect();
    all.iter()
        .filter_map(|r| match r {
            Record::Char(c) => {
                let face = match usize::try_from(-c.typeface.value) {
                    Ok(n) if n > 0 => styles.get(n - 1).cloned().unwrap_or_default(),
                    _ => format!("tf{}", c.typeface.value),
                };
                let code = c.mt_code.map_or("-".into(), |m| format!("{m:04X}"));
                let position = c.encoded8.map(|p| format!("@{p:02X}")).unwrap_or_default();
                Some(format!("{face}:{code}{position}"))
            }
            Record::Template(t) => Some(format!("T{}.{}", t.selector, t.variation)),
            _ => None,
        })
        .collect()
}

/// A character MathType draws from its own fonts: at a font position, or in its bracket style inside a template.
fn own_glyph(record: &Record) -> bool {
    match record {
        Record::Char(c) => {
            c.encoded8.is_some()
                || c.typeface.value == 22
                || c.mt_code.is_some_and(|code| code < 0x80)
        }
        _ => true,
    }
}

#[test]
fn every_symbol_is_written_as_mathtype_stores_it_or_refused() {
    let mut failures = Vec::new();
    for row in rows() {
        let latex = row["latex"].as_str().unwrap();
        let mathml = row["mathml"].as_str().unwrap();
        let native = convert::base64::decode(row["native"].as_str().unwrap()).unwrap();
        let theirs = mtef::from_equation_native(&native).unwrap();
        let placeholder = flat(&theirs.records)
            .iter()
            .any(|r| matches!(r, Record::Char(c) if c.mt_code == Some(0xFFFD)));
        let ours = convert::mathtype::write::from_mathml(mathml, false);
        let choice = EDITOR_CHOICES.iter().find(|(l, _)| *l == latex);
        match (placeholder, ours) {
            (false, Ok(ours)) => {
                let (a, b) = (described(&ours.records), described(&theirs.records));
                match (a == b, choice) {
                    (false, None) => failures.push(format!(
                        "{latex}: written {}, MathType stores {}",
                        a.join(" "),
                        b.join(" ")
                    )),
                    (true, Some((_, reason))) => {
                        failures.push(format!("{latex} is now written as the import ({reason})"))
                    }
                    _ => {}
                }
            }
            (false, Err(error)) => {
                failures.push(format!("{latex}: refused ({error}), MathType stores it"))
            }
            (true, Ok(ours)) if !flat(&ours.records).into_iter().all(own_glyph) => {
                failures.push(format!(
                    "{latex}: MathType has no glyph for it, written {}",
                    described(&ours.records).join(" ")
                ))
            }
            (true, Err(error)) if !error.starts_with("MathType has no character") => {
                failures.push(format!("{latex}: refused otherwise ({error})"))
            }
            (true, _) => {}
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every math symbol of the command table has MathType's import in the rows: a new symbol is measured
/// (core/convert/examples/mathtype_symbol_inputs.rs and the kit's symbols-run.ps1) before it is written.
#[test]
fn every_symbol_of_the_command_table_is_measured() {
    let measured: std::collections::HashSet<String> = rows()
        .iter()
        .map(|row| row["latex"].as_str().unwrap().to_string())
        .collect();
    let missing: Vec<String> = all()
        .filter(|c| matches!(c.what, What::Symbol(_)) && c.mode != Mode::Text)
        .map(|c| format!("\\{}", c.names[0]))
        .filter(|latex| !measured.contains(latex))
        .collect();
    assert!(missing.is_empty(), "not measured: {}", missing.join(" "));
}
