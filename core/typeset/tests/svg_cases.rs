//! The drawing against the TypeScript engine's: every LaTeX comparison case typeset from its own math list and drawn
//! as SVG must be the TypeScript engine's text exactly (target/typeset-compare/svg-cases.jsonl, written by
//! tools/typeset-compare/svg-cases.ts; skipped when that file is absent). Only while the engine moves to Rust.

mod common;

use serde_json::Value;
use std::collections::HashMap;
use typeset::shipout::ship_out;
use typeset::svg::{formula_svg_body, GlyphTable, SvgOptions};

#[test]
fn every_case_is_drawn_as_the_typescript_engine_draws_it() {
    let reference = common::repo().join("target/typeset-compare/svg-cases.jsonl");
    let Ok(text) = std::fs::read_to_string(&reference) else {
        eprintln!("skipped: run node tools/typeset-compare/svg-cases.ts first");
        return;
    };
    let want: HashMap<String, Value> = text
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let v: Value = serde_json::from_str(l).unwrap();
            (v["file"].as_str().unwrap().to_string(), v)
        })
        .collect();
    let dir = common::repo().join("ui/kernel/data/glyphs");
    let tables: HashMap<String, GlyphTable> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let name = e.path().file_stem()?.to_string_lossy().to_string();
            let t: GlyphTable =
                serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
            Some((name, t))
        })
        .collect();
    let glyphs = |tfm: &str| tables.get(tfm);
    let cache = common::cache();
    let mut differing = Vec::new();
    for (name, file) in common::case_files() {
        // cases recorded after the reference was written are not in it (the stored pictures guard them)
        let Some(w) = want.get(&name) else { continue };
        let got = match common::layout_case(&cache, &file) {
            Ok((_, b)) => {
                let ship = ship_out(&b);
                let opts = SvgOptions {
                    px_per_em: 16.0,
                    glyphs: &glyphs,
                    color: None,
                    atom_color: None,
                    hide_glyph: None,
                    ovals: Vec::new(),
                    overlays: Vec::new(),
                    id_prefix: Some("f".into()),
                };
                let r = formula_svg_body(&b, &ship, &opts);
                serde_json::json!({ "file": name, "body": r.body, "left": r.left, "right": r.right, "ascent": r.ascent, "descent": r.descent, "missing": r.missing })
            }
            Err(e) => serde_json::json!({ "file": name, "error": e }),
        };
        let same = if w.get("error").is_some() {
            got.get("error").is_some()
        } else {
            ["body", "missing"].iter().all(|k| got[k] == w[k])
                && ["left", "right", "ascent", "descent"]
                    .iter()
                    .all(|k| got[k].as_f64() == w[k].as_f64())
        };
        if !same {
            if differing.len() < 5 {
                let keys: Vec<&str> = ["body", "missing", "left", "right", "ascent", "descent"]
                    .into_iter()
                    .filter(|k| got[*k] != w[*k] && got[*k].as_f64() != w[*k].as_f64())
                    .collect();
                eprintln!(
                    "{name}: differs in {keys:?}: {:?} vs {:?}",
                    keys.first().map(|k| &got[*k]),
                    keys.first().map(|k| &w[*k])
                );
                let (g, e) = (
                    got["body"].as_str().unwrap_or(""),
                    w["body"].as_str().unwrap_or(""),
                );
                let at = g
                    .bytes()
                    .zip(e.bytes())
                    .position(|(a, b)| a != b)
                    .unwrap_or(g.len().min(e.len()));
                eprintln!(
                    "{name}: got {:?} want {:?} | at {at}: {:?} vs {:?}",
                    got.get("error").or(got.get("right")),
                    w.get("error").or(w.get("right")),
                    &g[at.saturating_sub(20)..(at + 60).min(g.len())],
                    &e[at.saturating_sub(20)..(at + 60).min(e.len())]
                );
            }
            differing.push(name);
        }
    }
    assert!(
        differing.is_empty(),
        "{} cases drawn differently: {:?}",
        differing.len(),
        &differing[..differing.len().min(20)]
    );
}
