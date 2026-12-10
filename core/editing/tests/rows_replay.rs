//! The rows against today's editor: the sessions recorded from the TypeScript editor page (testing/corpus/editing/
//! rows.jsonl, recorded from the TypeScript editor before its removal) replay with the same rows, selections, active row, caret level
//! and input mode after every key, but the sessions rows-known-differences.json lists with their reasons. Only while the
//! editor moves to Rust.

mod common;

use common::{key_of, mode_name};
use editing::rows::Rows;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use typeset::render::EngineSvgOptions;

/// Every row's LaTeX and selection, the active row, its caret level and input mode.
type State = (Vec<(String, usize, usize)>, usize, usize, String);

fn state(r: &Rows) -> State {
    let rows = r
        .rows
        .iter()
        .map(|row| {
            let m = &row.editor.model;
            (m.latex(), m.anchor(), m.position())
        })
        .collect();
    let m = &r.active_editor().model;
    (
        rows,
        r.active,
        m.caret_level(),
        mode_name(m.mode()).to_string(),
    )
}

fn want(v: &Value) -> State {
    let rows = v[0]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            (
                row[0].as_str().expect("LaTeX").to_string(),
                row[1].as_u64().expect("anchor") as usize,
                row[2].as_u64().expect("position") as usize,
            )
        })
        .collect();
    (
        rows,
        v[1].as_u64().expect("active row") as usize,
        v[2].as_u64().expect("level") as usize,
        v[3].as_str().expect("mode").to_string(),
    )
}

#[test]
fn the_row_sessions_replay_as_today_s_editor_recorded_them() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/editing/rows.jsonl");
    let text = std::fs::read_to_string(&path).expect("the recorded sessions");
    let mut differing: Vec<(String, String)> = Vec::new();
    let mut first_key: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let w: Value = serde_json::from_str(line).expect("JSON");
        let name = w["name"].as_str().expect("a name");
        let steps = w["steps"].as_array().expect("steps");
        let keys = w["keys"].as_array().expect("keys");
        total += 1;
        // the session starts from the formula and caret today's editor held when it opened it
        let start = want(&steps[0]);
        let (latex, anchor, position) = &start.0[0];
        let mut r = Rows::new(latex, EngineSvgOptions::default()).expect("a corpus formula");
        r.rows[0].editor.model.set_selection(*anchor, *position);
        for (i, k) in keys.iter().enumerate() {
            let k = k.as_str().expect("a key");
            let (key, m) = key_of(k);
            r.key(key, m);
            let got = state(&r);
            let w = want(&steps[i + 1]);
            if got != w {
                *first_key.entry(k.to_string()).or_default() += 1;
                differing.push((
                    name.to_string(),
                    format!("{name} key {i} {k:?}:\n    got  {got:?}\n    want {w:?}"),
                ));
                break;
            }
        }
    }
    eprintln!(
        "{total} sessions, {} differ; first differing key: {first_key:?}",
        differing.len()
    );
    // sessions where the rows do differently from today's editor, with the reason
    let known: Value = serde_json::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../testing/corpus/editing/rows-known-differences.json"),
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
