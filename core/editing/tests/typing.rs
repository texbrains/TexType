//! Typing against today's editor: the sessions recorded from the TypeScript editor page (testing/corpus/editing/
//! typing.jsonl, written by tools/editing-record/record.mjs) replay with the same LaTeX, selection, caret level and
//! input mode after every key. Only while the editor moves to Rust.

use editing::editor::{Editor, Key, Modifiers};
use editing::model::Mode;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use typeset::render::EngineSvgOptions;

fn key_of(name: &str) -> (Key, Modifiers) {
    let mut m = Modifiers::default();
    let mut rest = name;
    if name.len() > 1 {
        while let Some((modifier, tail)) = rest
            .split_once('+')
            .filter(|(a, _)| matches!(*a, "Shift" | "Ctrl" | "Alt"))
        {
            match modifier {
                "Shift" => m.shift = true,
                "Ctrl" => m.ctrl = true,
                _ => m.alt = true,
            }
            rest = tail;
        }
    }
    let key = match rest {
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Tab" => Key::Tab,
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "ArrowLeft" => Key::Left,
        "ArrowRight" => Key::Right,
        "ArrowUp" => Key::Up,
        "ArrowDown" => Key::Down,
        "Home" => Key::Home,
        "End" => Key::End,
        c => {
            let ch = c.chars().next().expect("a character");
            if ch.is_uppercase() {
                m.shift = true;
            }
            Key::Char(ch)
        }
    };
    (key, m)
}

fn state(e: &Editor) -> (String, usize, usize, usize, &'static str) {
    let m = &e.model;
    let mode = match m.mode {
        Mode::Math => "math",
        Mode::Text => "text",
        Mode::Latex => "latex",
    };
    (m.latex(), m.anchor(), m.position(), m.caret_level(), mode)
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
