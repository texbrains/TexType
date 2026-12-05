//! The editing core against the TypeScript editing core: the sessions recorded on every formula of the picture corpus
//! (target/typeset-compare/editing.jsonl, written by tools/typeset-compare/editing-record.mjs; skipped when that file
//! is absent) replay with the same selection and caret level after every step: Right/Left walks, Tab/Shift+Tab walks,
//! Shift+Right/Shift+Left walks, Home/End and Up/Down (with and without Shift) from every stop, clicks, double clicks
//! and triple clicks. Formulas the Rust engine reads differently (geometry-known-differences.json) are not compared.
//! Only while the editor moves to Rust.

use editing::navigation::{
    go_to_stop, move_horizontal, move_to_slot_edge, tab, vertical, Direction,
};
use editing::pointer::{hit_test, item_at, Frame};
use editing::selection::{extend, select_item, select_slot};
use editing::stops::allowed_stops;
use editing::Model;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use typeset::render::EngineSvgOptions;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn state(m: &Model) -> [usize; 3] {
    [m.anchor(), m.position(), m.caret_level()]
}

fn want_state(v: &Value) -> Option<[usize; 3]> {
    let a = v.as_array()?;
    Some([
        a[0].as_u64()? as usize,
        a[1].as_u64()? as usize,
        a[2].as_u64()? as usize,
    ])
}

fn walk(m: &mut Model, limit: usize, press: &mut dyn FnMut(&mut Model)) -> Vec<[usize; 3]> {
    let mut out = Vec::new();
    let mut last = state(m);
    for _ in 0..limit {
        press(m);
        let s = state(m);
        if s == last {
            break;
        }
        out.push(s);
        last = s;
    }
    out
}

fn compare_walk(kind: &str, got: &[[usize; 3]], want: &Value) -> Option<String> {
    let want: Vec<[usize; 3]> = want.as_array()?.iter().filter_map(want_state).collect();
    if got == want.as_slice() {
        return None;
    }
    let i = got
        .iter()
        .zip(&want)
        .position(|(a, b)| a != b)
        .unwrap_or(got.len().min(want.len()));
    Some(format!(
        "{kind} step {i}: {:?} vs {:?}",
        got.get(i),
        want.get(i)
    ))
}

/// A key pressed at a stop.
type Key<'a> = &'a dyn Fn(&mut Model);

fn replay(source: &str, w: &Value) -> Result<Option<String>, String> {
    let mut m = Model::from_latex(source, Default::default())?;
    m.lay_out(&EngineSvgOptions::default())?;
    if m.last_offset() + 1 != w["offsets"].as_u64().unwrap_or(0) as usize {
        return Ok(Some(format!(
            "{} offsets vs {}",
            m.last_offset() + 1,
            w["offsets"]
        )));
    }
    let stops = allowed_stops(&m);
    let want_stops: Vec<usize> = w["stops"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_u64().map(|x| x as usize))
                .collect()
        })
        .unwrap_or_default();
    if stops != want_stops {
        return Ok(Some(format!("stops {stops:?} vs {want_stops:?}")));
    }
    let limit = 4 * (m.last_offset() + 2);
    let (first, last) = (stops[0], *stops.last().expect("stops"));
    type Press<'a> = Box<dyn FnMut(&mut Model) + 'a>;
    let walks: Vec<(&str, usize, Press)> = vec![
        (
            "right",
            first,
            Box::new(|m: &mut Model| {
                move_horizontal(m, Direction::Forward);
            }),
        ),
        (
            "left",
            last,
            Box::new(|m: &mut Model| {
                move_horizontal(m, Direction::Back);
            }),
        ),
        (
            "tab",
            first,
            Box::new(move |m: &mut Model| {
                tab(m, Direction::Forward, &mut |_| false);
            }),
        ),
        (
            "shiftTab",
            last,
            Box::new(|m: &mut Model| {
                tab(m, Direction::Back, &mut |_| false);
            }),
        ),
        (
            "extendRight",
            first,
            Box::new(|m: &mut Model| {
                extend(m, Direction::Forward);
            }),
        ),
        (
            "extendLeft",
            last,
            Box::new(|m: &mut Model| {
                extend(m, Direction::Back);
            }),
        ),
    ];
    for (kind, from, mut press) in walks {
        go_to_stop(&mut m, from);
        let got = walk(&mut m, limit, &mut *press);
        if let Some(d) = compare_walk(kind, &got, &w[kind]) {
            return Ok(Some(d));
        }
    }
    for f in w["from"].as_array().into_iter().flatten() {
        let stop = f["stop"].as_u64().unwrap_or(0) as usize;
        let keys: [(&str, Key); 6] = [
            ("up", &|m| {
                vertical(m, Direction::Back, false);
            }),
            ("down", &|m| {
                vertical(m, Direction::Forward, false);
            }),
            ("home", &|m| {
                move_to_slot_edge(m, Direction::Back, true);
            }),
            ("end", &|m| {
                move_to_slot_edge(m, Direction::Forward, true);
            }),
            ("shiftUp", &|m| {
                vertical(m, Direction::Back, true);
            }),
            ("shiftDown", &|m| {
                vertical(m, Direction::Forward, true);
            }),
        ];
        for (name, key) in keys {
            go_to_stop(&mut m, stop);
            key(&mut m);
            if Some(state(&m)) != want_state(&f[name]) {
                return Ok(Some(format!(
                    "{name} from {stop}: {:?} vs {}",
                    state(&m),
                    f[name]
                )));
            }
        }
    }
    let fr = &w["frame"];
    let num = |v: &Value| v.as_f64().unwrap_or(0.0);
    let frame = Frame {
        left: num(&fr["left"]),
        baseline_top: num(&fr["baselineTop"]),
        px_per_sp: num(&fr["pxPerSp"]),
        band_top: num(&fr["bandTop"]),
        band_bottom: num(&fr["bandBottom"]),
        scale: num(&fr["scale"]),
        font_px: num(&fr["fontPx"]),
    };
    for c in w["clicks"].as_array().into_iter().flatten() {
        let (x, y) = (num(&c[0]), num(&c[1]));
        let stop = hit_test(&m, &frame, x, y);
        if stop != c[2].as_u64().map(|s| s as usize) {
            return Ok(Some(format!("click at {x},{y}: {stop:?} vs {}", c[2])));
        }
        go_to_stop(&mut m, first);
        let point = frame.to_formula(x, y);
        let double = item_at(&m, point).map(|item| {
            select_item(&mut m, item);
            state(&m)
        });
        if double != want_state(&c[3]) {
            return Ok(Some(format!(
                "double click at {x},{y}: {double:?} vs {}",
                c[3]
            )));
        }
        let triple = stop.map(|s| {
            go_to_stop(&mut m, first);
            select_slot(&mut m, s);
            state(&m)
        });
        if triple != want_state(&c[4]) {
            return Ok(Some(format!(
                "triple click at {x},{y}: {triple:?} vs {}",
                c[4]
            )));
        }
    }
    Ok(None)
}

#[test]
fn the_sessions_replay_as_the_typescript_core_recorded_them() {
    let Ok(text) = std::fs::read_to_string(repo().join("target/typeset-compare/editing.jsonl"))
    else {
        eprintln!("skipped: run node tools/typeset-compare/editing-record.mjs first");
        return;
    };
    let known: Value = serde_json::from_str(
        &std::fs::read_to_string(
            repo().join("testing/corpus/tex-layout/geometry-known-differences.json"),
        )
        .expect("the known differences"),
    )
    .expect("JSON");
    let known: Vec<&str> = known["formulas"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut differing: Vec<(String, String)> = Vec::new();
    let mut compared = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let w: Value = serde_json::from_str(line).expect("JSON");
        let source = w["source"].as_str().expect("a source");
        if known.contains(&source) {
            continue;
        }
        compared += 1;
        match replay(source, &w) {
            Ok(None) => {}
            Ok(Some(d)) => differing.push((source.to_string(), d)),
            Err(e) => differing.push((source.to_string(), format!("error {e}"))),
        }
    }
    let mut kinds: HashMap<String, usize> = HashMap::new();
    for (_, d) in &differing {
        *kinds
            .entry(d.split([' ', ':']).next().unwrap_or("").to_string())
            .or_default() += 1;
    }
    eprintln!(
        "{compared} formulas replayed, {} differ: {kinds:?}",
        differing.len()
    );
    for (f, d) in differing.iter().take(40) {
        eprintln!("  {f}: {d}");
    }
    assert!(differing.is_empty(), "{} formulas differ", differing.len());
}
