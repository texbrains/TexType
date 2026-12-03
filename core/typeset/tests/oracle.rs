//! The engine against real LaTeX: every comparison case (testing/corpus/tex-layout/cases, made from LaTeX's own
//! \showlists and box output) is typeset from TeX's own math list and must match LaTeX to the scaled point, except
//! the cases known-differences.json lists with their reason (the same expectation as ui/kernel/test/oracle.test.ts).

mod common;

use serde_json::Value;
use std::path::Path;
use typeset::arith::{js_round, print_scaled};
use typeset::latex::FontCache;
use typeset::shipout::ship_out;

fn sp(pt: &Value) -> i64 {
    js_round(pt.as_f64().unwrap_or(0.0) * 65536.0)
}

/// The problems of one case (empty: matches LaTeX).
fn compare_case(cache: &FontCache, file: &Path) -> Vec<String> {
    let (c, b) = match common::layout_case(cache, file) {
        Ok(v) => v,
        Err(e) => return vec![format!("error: {e}")],
    };
    let res = ship_out(&b);
    let mut problems = Vec::new();
    let got = format!(
        "{}+{}x{}",
        print_scaled(b.height),
        print_scaled(b.depth),
        print_scaled(b.width)
    );
    let raw = &c["box"]["raw"];
    let want = format!(
        "{}+{}x{}",
        raw[0].as_str().unwrap_or(""),
        raw[1].as_str().unwrap_or(""),
        raw[2].as_str().unwrap_or("")
    );
    if want != got {
        problems.push(format!("box {got} != TeX {want}"));
    }
    let glyphs = c["glyphs"].as_array().cloned().unwrap_or_default();
    if res.glyphs.len() != glyphs.len() {
        problems.push(format!(
            "glyph count {} != {}",
            res.glyphs.len(),
            glyphs.len()
        ));
    }
    for (i, (g, e)) in res.glyphs.iter().zip(&glyphs).enumerate() {
        let ok = g.font.name == e["font"].as_str().unwrap_or("")
            && g.font.size == sp(&e["size"])
            && g.ch == e["code"].as_i64().unwrap_or(-1)
            && g.x == sp(&e["x"])
            && g.y == sp(&e["y"]);
        if !ok {
            problems.push(format!(
                "glyph {i}: {:?} {} ({},{}) != TeX {} {} ({},{})",
                g.font,
                g.ch,
                g.x,
                g.y,
                e["font"],
                e["code"],
                sp(&e["x"]),
                sp(&e["y"])
            ));
        }
    }
    let rules = c["rules"].as_array().cloned().unwrap_or_default();
    if res.rules.len() != rules.len() {
        problems.push(format!("rule count {} != {}", res.rules.len(), rules.len()));
    }
    for (i, (r, e)) in res.rules.iter().zip(&rules).enumerate() {
        if r.x != sp(&e["x"])
            || r.y != sp(&e["y"])
            || r.width != sp(&e["w"])
            || r.height != sp(&e["h"])
        {
            problems.push(format!(
                "rule {i}: ({},{},{},{}) != TeX ({},{},{},{})",
                r.x,
                r.y,
                r.width,
                r.height,
                sp(&e["x"]),
                sp(&e["y"]),
                sp(&e["w"]),
                sp(&e["h"])
            ));
        }
    }
    problems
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
