//! The whole picture path against real LaTeX: every comparison case's source is read, laid out and shipped out as
//! the app draws it (render::layout_formula: expansion, parser, layout, TeX, shipout) and must match LaTeX's own
//! glyphs and rules to the scaled point (as tests/oracle.rs compares, which starts from TeX's math list), except
//! the cases the profile's known-differences file lists. TYPESET_LATEX_PATH_WRITE=1 writes the files anew (listed
//! reasons are kept; a new difference gets "today: <first problem>").

mod common;

use serde_json::Value;
use std::path::PathBuf;
use typeset::render::{layout_formula, ChineseFont, EngineSvgOptions, LetterFont};

fn corpus() -> PathBuf {
    common::repo().join("testing/corpus/tex-layout")
}

fn options(display: bool, letter: LetterFont) -> EngineSvgOptions {
    EngineSvgOptions {
        display_mode: display,
        font_size_px: 16.0,
        color: "#000000".into(),
        id_prefix: Some("f".into()),
        letter,
        chinese: ChineseFont::System,
        spacing: None,
    }
}

/// The problems of one case drawn from its source (empty: matches LaTeX).
fn compare_case(c: &Value, letter: LetterFont) -> Vec<String> {
    let source = c["source"].as_str().unwrap_or("");
    let display = c["style"].as_str() == Some("display");
    match layout_formula(source, &options(display, letter)) {
        Ok(s) => common::compare_with_latex(c, (s.height, s.depth, s.width), &s.glyphs, &s.rules),
        Err(e) => vec![format!("error: {e}")],
    }
}

fn check(cases: &str, known_file: &str, letter: LetterFont) {
    let known_path = corpus().join(known_file);
    let known: Vec<Value> = std::fs::read_to_string(&known_path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let reason_of = |name: &str| {
        known
            .iter()
            .find(|k| k["file"].as_str() == Some(name))
            .and_then(|k| k["reason"].as_str())
            .map(str::to_string)
    };
    let files = common::case_files_in(&corpus().join(cases));
    let mut differing = Vec::new();
    let mut listing = Vec::new();
    for (name, file) in &files {
        let c: Value =
            serde_json::from_str(&std::fs::read_to_string(file).expect("case")).expect("case json");
        let problems = compare_case(&c, letter);
        if problems.is_empty() {
            continue;
        }
        let reason = reason_of(name);
        if reason.is_none() {
            eprintln!(
                "{name}: {}",
                problems
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
        let reason = reason.unwrap_or_else(|| format!("today: {}", problems[0]));
        let quote = |v: &Value| serde_json::to_string(v).expect("json");
        listing.push(format!(
            "  {{\n    \"file\": {},\n    \"source\": {},\n    \"reason\": {}\n  }}",
            quote(&Value::from(name.as_str())),
            quote(&c["source"]),
            quote(&Value::from(reason))
        ));
        differing.push(name.clone());
    }
    eprintln!(
        "{cases}: {} of {} cases match LaTeX on the whole path",
        files.len() - differing.len(),
        files.len()
    );
    if std::env::var("TYPESET_LATEX_PATH_WRITE").is_ok_and(|v| v == "1") {
        let text = format!("[\n{}\n]\n", listing.join(",\n"));
        std::fs::write(&known_path, text).expect("known differences");
        return;
    }
    let known: Vec<String> = known
        .iter()
        .map(|k| k["file"].as_str().unwrap_or("").to_string())
        .collect();
    assert!(files.len() > 400, "{} cases", files.len());
    assert_eq!(differing, known);
}

#[test]
fn the_whole_path_matches_latex_but_the_known_differences_computer_modern() {
    check(
        "cases",
        "latex-path-known-differences-cm.json",
        LetterFont::Katex,
    );
}

#[test]
fn the_whole_path_matches_latex_but_the_known_differences_newtx() {
    check(
        "profiles/ntx/cases",
        "latex-path-known-differences-ntx.json",
        LetterFont::Times,
    );
}
