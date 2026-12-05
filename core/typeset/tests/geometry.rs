//! The editor geometry against the TypeScript editor's: for every formula of the picture corpus, in both font
//! profiles, the caret stops (place, band, region, underline, levels), the empty-slot markers and the drawn box must
//! be the TypeScript editor's (target/typeset-compare/geometry.jsonl, written by
//! tools/typeset-compare/editor-geometry.mjs; skipped when that file is absent). The offsets come from the dump (the
//! editing model's order is the editing core's, ported later); the atoms are found by their paths. Formulas the Rust
//! engine reads or lays out differently are listed in testing/corpus/tex-layout/geometry-known-differences.json.
//! Only while the editor moves to Rust.

mod common;

use serde_json::Value;
use typeset::geometry::{build_editor_geometry, CaretGeometry, GeometryModel, Side};
use typeset::parse::atoms::array::array_data;
use typeset::parse::{AtomId, Branch, BranchName, Tree};
use typeset::render::{editor_layout, EngineSvgOptions, LetterFont};

struct Offsets(Vec<Option<AtomId>>);

impl GeometryModel for Offsets {
    fn at(&self, offset: usize) -> Option<AtomId> {
        self.0.get(offset).copied().flatten()
    }
    fn last_offset(&self) -> usize {
        self.0.len().saturating_sub(1)
    }
}

fn branch_of(step: &Value) -> Option<Branch> {
    match step {
        Value::String(name) => BranchName::ALL
            .into_iter()
            .find(|b| format!("{b:?}").to_lowercase() == *name)
            .map(Branch::Named),
        Value::Array(rc) => Some(Branch::Cell(
            rc[0].as_u64()? as usize,
            rc[1].as_u64()? as usize,
        )),
        _ => None,
    }
}

fn atom_at(tree: &Tree, path: &Value) -> Option<AtomId> {
    let mut a = tree.root;
    for step in path.as_array()? {
        let branch = branch_of(&step[0])?;
        let index = step[1].as_u64()? as usize;
        let list = match branch {
            Branch::Named(n) => tree.branch(a, n)?.clone(),
            Branch::Cell(r, c) => array_data(tree, a)?.rows.get(r)?.get(c)?.clone()?,
        };
        a = *list.get(index)?;
    }
    Some(a)
}

fn same(a: f64, b: &Value) -> bool {
    b.as_f64().is_some_and(|b| (a - b).abs() < 1e-6)
}

/// The first difference between a stop and the TypeScript one, or None.
fn stop_difference(tree: &Tree, got: &Option<CaretGeometry>, want: &Value) -> Option<String> {
    match (got, want) {
        (None, Value::Null) => None,
        (None, _) => Some("no stop".into()),
        (Some(_), Value::Null) => Some("a stop where TypeScript has none".into()),
        (Some(g), w) => {
            for (name, v) in [
                ("x", g.x),
                ("top", g.top),
                ("bottom", g.bottom),
                ("baseline", g.baseline),
                ("scale", g.scale),
            ] {
                if !same(v, &w[name]) {
                    return Some(format!("{name} {v} vs {}", w[name]));
                }
            }
            let side = match g.side {
                Side::Left => "left",
                Side::Center => "center",
            };
            if w["side"] != side {
                return Some(format!("side {side} vs {}", w["side"]));
            }
            if g.underline != w["underline"].as_bool().unwrap_or(false) {
                return Some(format!("underline {} vs {}", g.underline, w["underline"]));
            }
            match (&g.region, &w["region"]) {
                (None, Value::Null) => {}
                (Some(r), wr) if !wr.is_null() => {
                    for (name, v) in [
                        ("x0", r.x0),
                        ("x1", r.x1),
                        ("top", r.top),
                        ("bottom", r.bottom),
                    ] {
                        if !same(v, &wr[name]) {
                            return Some(format!("region {name} {v} vs {}", wr[name]));
                        }
                    }
                }
                (r, wr) => return Some(format!("region {r:?} vs {wr}")),
            }
            let empty = if w["empty"].is_null() {
                None
            } else {
                atom_at(tree, &w["empty"])
            };
            if g.empty != empty {
                return Some(format!("empty {:?} vs {}", g.empty, w["empty"]));
            }
            match (&g.levels, &w["levels"]) {
                (None, Value::Null) => None,
                (Some(levels), Value::Array(wl)) if levels.len() == wl.len() => {
                    levels.iter().zip(wl).enumerate().find_map(|(i, (l, w))| {
                        stop_difference(tree, &Some(l.clone()), w)
                            .map(|d| format!("level {i}: {d}"))
                    })
                }
                (l, wl) => Some(format!(
                    "levels {} vs {}",
                    l.as_ref().map_or(0, Vec::len),
                    wl.as_array().map_or(0, Vec::len)
                )),
            }
        }
    }
}

#[test]
fn the_geometry_is_the_typescript_editors() {
    let reference = common::repo().join("target/typeset-compare/geometry.jsonl");
    let Ok(text) = std::fs::read_to_string(&reference) else {
        eprintln!("skipped: run node tools/typeset-compare/editor-geometry.mjs first");
        return;
    };
    let mut differing = Vec::new();
    let mut compared = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let w: Value = serde_json::from_str(line).expect("a JSON line");
        let source = w["source"].as_str().expect("a source");
        let letter = if w["letter"] == "times" {
            LetterFont::Times
        } else {
            LetterFont::Katex
        };
        let opts = EngineSvgOptions {
            display_mode: w["display"].as_bool().unwrap_or(true),
            letter,
            ..EngineSvgOptions::default()
        };
        let result = editor_layout(source, &opts, |laid| -> Option<String> {
            let offsets = w["offsets"].as_array()?;
            let model = Offsets(offsets.iter().map(|p| atom_at(laid.tree, p)).collect());
            if let Some(i) = model.0.iter().position(Option::is_none) {
                return Some(format!("offset {i}: no atom at {}", offsets[i]));
            }
            // the same atoms (the command table reads some commands differently from the TypeScript kernel)
            let types = w["types"].as_array()?;
            let commands = w["commands"].as_array()?;
            for (i, a) in model.0.iter().enumerate() {
                let atom = laid.tree.atom(a.expect("found above"));
                let ty = atom.type_.map(|t| t.as_str());
                if types[i].as_str() != ty || commands[i].as_str().unwrap_or("") != atom.command {
                    return Some(format!(
                        "offset {i}: no atom at {} (another atom: {ty:?} {} vs {} {})",
                        offsets[i], atom.command, types[i], commands[i]
                    ));
                }
            }
            let g = build_editor_geometry(
                &model,
                &laid.geometry,
                laid.caret,
                laid.align_markers.is_empty(),
            );
            for (name, v) in [
                ("width", g.width),
                ("height", g.height),
                ("depth", g.depth),
                ("right", g.right),
            ] {
                if !same(v, &w[name]) {
                    return Some(format!("{name} {v} vs {}", w[name]));
                }
            }
            let stops = w["stops"].as_array()?;
            if stops.len() != g.stops.len() {
                return Some(format!("{} stops vs {}", g.stops.len(), stops.len()));
            }
            for (i, (got, want)) in g.stops.iter().zip(stops).enumerate() {
                if let Some(d) = stop_difference(laid.tree, got, want) {
                    return Some(format!("stop {i}: {d}"));
                }
            }
            let markers = w["markers"].as_array()?;
            if markers.len() != g.markers.len() {
                return Some(format!("{} markers vs {}", g.markers.len(), markers.len()));
            }
            for m in markers {
                let atom = atom_at(laid.tree, &m["atom"])?;
                let Some(r) = g.markers.get(&atom) else {
                    return Some(format!("no marker at {}", m["atom"]));
                };
                for (name, v) in [("x0", r.x0), ("x1", r.x1), ("y0", r.y0), ("y1", r.y1)] {
                    if !same(v, &m[name]) {
                        return Some(format!("marker {name} {v} vs {}", m[name]));
                    }
                }
            }
            None
        });
        let difference = match (result, w.get("error")) {
            (Err(e), Some(we)) => {
                (e != we.as_str().unwrap_or("")).then(|| format!("error {e} vs {we}"))
            }
            (Err(e), None) => Some(format!("error {e}")),
            (Ok(_), Some(we)) => Some(format!("no error vs {we}")),
            (Ok(d), None) => d,
        };
        compared += 1;
        if let Some(d) = difference {
            differing.push((source.to_string(), d));
        }
    }
    // a formula read or laid out differently (other atoms, another width) is a known difference of the engine, not
    // of the geometry
    let known: Value = serde_json::from_str(
        &std::fs::read_to_string(
            common::repo().join("testing/corpus/tex-layout/geometry-known-differences.json"),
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
    let (read_differently, geometry): (Vec<_>, Vec<_>) = differing
        .iter()
        .partition(|(_, d)| d.starts_with("offset ") || d.starts_with("width "));
    let mut unexpected: Vec<&str> = read_differently
        .iter()
        .map(|(f, _)| f.as_str())
        .filter(|f| !known.contains(f))
        .collect();
    unexpected.dedup();
    eprintln!(
        "{compared} formulas compared; {} read or laid out differently (known)",
        read_differently.len()
    );
    for (f, d) in &geometry {
        eprintln!("  geometry: {f}: {d}");
    }
    for f in &unexpected {
        eprintln!("  read differently, not in the known list: {f}");
    }
    assert!(
        geometry.is_empty() && unexpected.is_empty(),
        "{} geometry differences, {} new readings",
        geometry.len(),
        unexpected.len()
    );
}
