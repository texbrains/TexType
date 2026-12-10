//! Typing against today's editor: the sessions recorded from the TypeScript editor page (testing/corpus/editing/
//! typing.jsonl, recorded from the TypeScript editor before its removal) replay with the same LaTeX, selection, caret level and
//! input mode after every key. Only while the editor moves to Rust.

mod common;

use common::{key_of, mode_name};
use editing::editor::Editor;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use typeset::render::EngineSvgOptions;

fn state(e: &Editor) -> (String, usize, usize, usize, &'static str) {
    let m = &e.model;
    (
        m.latex(),
        m.anchor(),
        m.position(),
        m.caret_level(),
        mode_name(m.mode()),
    )
}

fn want(v: &Value) -> (String, usize, usize, usize, String) {
    (
        v[0].as_str().unwrap_or("").to_string(),
        v[1].as_u64().unwrap_or(0) as usize,
        v[2].as_u64().unwrap_or(0) as usize,
        v[3].as_u64().unwrap_or(0) as usize,
        v[4].as_str().unwrap_or("").to_string(),
    )
}

#[test]
fn the_typing_sessions_replay_as_today_s_editor_recorded_them() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/editing/typing.jsonl");
    let text = std::fs::read_to_string(&path).expect("the recorded sessions");
    let mut differing: Vec<(String, String)> = Vec::new();
    let mut first_key: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let w: Value = serde_json::from_str(line).expect("JSON");
        let name = w["name"].as_str().unwrap_or("");
        let steps = w["steps"].as_array().expect("steps");
        let keys = w["keys"].as_array().expect("keys");
        total += 1;
        // the session starts from the formula and caret today's editor held (the editor page normalizes stored LaTeX
        // when it opens a formula; that is the host's, not the editing core's)
        let start = want(&steps[0]);
        let Ok(mut e) = Editor::from_latex(&start.0, EngineSvgOptions::default()) else {
            differing.push((
                name.to_string(),
                format!("{name}: the formula cannot be read"),
            ));
            continue;
        };
        e.model.set_selection(start.1, start.2);
        let mut failed = None;
        for (i, k) in keys.iter().enumerate() {
            let (key, m) = key_of(k.as_str().unwrap_or(""));
            e.key(key, m);
            let got = state(&e);
            let w = want(&steps[i + 1]);
            if (got.0.as_str(), got.1, got.2, got.3, got.4)
                != (w.0.as_str(), w.1, w.2, w.3, w.4.as_str())
            {
                failed = Some((i, k.as_str().unwrap_or("").to_string(), got, w));
                break;
            }
        }
        if let Some((i, k, got, w)) = failed {
            *first_key.entry(k.clone()).or_default() += 1;
            differing.push((
                name.to_string(),
                format!("{name} [{}] key {i} {k:?}: {got:?} vs {w:?}", w.0),
            ));
        }
    }
    eprintln!(
        "{total} sessions, {} differ; first differing key: {first_key:?}",
        differing.len()
    );
    // sessions whose formula the engine reads as TeX does and the editor page does not
    let known: Value = serde_json::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../testing/corpus/editing/typing-known-differences.json"),
        )
        .expect("the known differences"),
    )
    .expect("JSON");
    let known: Vec<&str> = known["sessions"]
        .as_object()
        .expect("sessions")
        .keys()
        .map(String::as_str)
        .collect();
    let unexpected: Vec<&String> = differing
        .iter()
        .filter(|(n, _)| !known.contains(&n.as_str()))
        .map(|(_, d)| d)
        .collect();
    let stale: Vec<&&str> = known
        .iter()
        .filter(|k| !differing.iter().any(|(n, _)| n == **k))
        .collect();
    for d in unexpected.iter().take(40) {
        eprintln!("  {d}");
    }
    assert!(
        stale.is_empty(),
        "listed as known differences but replaying as recorded: {stale:?}"
    );
    assert!(
        unexpected.is_empty(),
        "{} sessions differ",
        unexpected.len()
    );
}
