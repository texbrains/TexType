//! The engine against real LaTeX: every comparison case (testing/corpus/tex-layout/cases, made from LaTeX's own
//! \showlists and box output) is typeset from TeX's own math list and must match LaTeX to the scaled point, except
//! the cases known-differences.json lists with their reason (the same expectation as ui/kernel/test/oracle.test.ts).

mod common;

use serde_json::Value;
use std::path::Path;
use typeset::latex::FontCache;
use typeset::shipout::ship_out;

/// The problems of one case (empty: matches LaTeX).
fn compare_case(cache: &FontCache, file: &Path) -> Vec<String> {
    let (c, b) = match common::layout_case(cache, file) {
        Ok(v) => v,
        Err(e) => return vec![format!("error: {e}")],
    };
    let res = ship_out(&b);
    common::compare_with_latex(&c, (b.height, b.depth, b.width), &res.glyphs, &res.rules)
}

#[test]
fn the_engine_matches_latex_on_every_case_but_the_known_differences() {
    let corpus = common::repo().join("testing/corpus/tex-layout");
    let known: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(corpus.join("known-differences.json")).unwrap(),
    )
    .unwrap();
    let known: Vec<String> = known
        .iter()
        .map(|k| k["file"].as_str().unwrap_or("").to_string())
        .collect();
    let cache = common::cache();
    let mut differing = Vec::new();
    let files = common::case_files();
    for (name, file) in &files {
        let problems = compare_case(&cache, file);
        if !problems.is_empty() {
            if !known.contains(name) {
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
            differing.push(name.clone());
        }
    }
    assert!(files.len() > 400, "{} cases", files.len());
    assert_eq!(differing, known);
}
