//! The invariants of ui/kernel/EDITING.md §8 on every formula of the picture corpus (the ones that need no typing):
//! 1. Right and Left walks visit the same allowed stops in opposite order, each once;
//! 2. within one slot the caret's x never decreases on Right;
//! 3. each press moves the caret visibly (no two consecutive stops with the same caret);
//! 6. a click at the middle of a stop's caret bar returns that stop, or a stop whose caret stands at the same place;
//! 8. the caret of an empty slot touches its marker's left edge and spans its height.
//!
//! Today's editor breaks some of them (testing/corpus/editing/invariant-exceptions.json): the port keeps them.

use editing::navigation::{go_to_stop, move_horizontal, Direction};
use editing::pointer::{hit_test, Frame};
use editing::stops::allowed_stops;
use editing::structures::slot_of;
use editing::Model;
use std::path::PathBuf;
use typeset::render::EngineSvgOptions;

const TEN_PT: f64 = 10.0 * 65536.0;

fn corpus() -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/tex-layout/svg-extra-cm.jsonl");
    let mut out: Vec<String> = std::fs::read_to_string(path)
        .expect("the corpus")
        .lines()
        .filter_map(|l| {
            serde_json::from_str::<serde_json::Value>(l).ok()?["source"]
                .as_str()
                .map(str::to_string)
        })
        .filter(|s| !s.is_empty())
        .collect();
    out.dedup();
    out
}

#[test]
fn every_formula_keeps_the_caret_invariants() {
    let mut broken: Vec<String> = Vec::new();
    let mut checked = 0;
    for source in corpus() {
        let Ok(mut m) = Model::from_latex(&source, Default::default()) else {
            continue;
        };
        if m.lay_out(&EngineSvgOptions::default()).is_err() {
            continue;
        }
        checked += 1;
        let stops = allowed_stops(&m);
        let (first, last) = (stops[0], *stops.last().expect("stops"));
        // 1. the walks (levels count as places of their own)
        // the stop the caret stands at (an empty slot's placeholder is selected)
        let place = |m: &Model| {
            (
                if m.selection_is_placeholder() {
                    m.anchor().min(m.position())
                } else {
                    m.position()
                },
                m.caret_level(),
            )
        };
        let walk = |m: &mut Model, from: usize, d: Direction| {
            go_to_stop(m, from);
            if d == Direction::Back {
                // End: outside every operand that ends there
                while m.caret_level() + 1 < m.level_count(from) {
                    move_horizontal(m, Direction::Forward);
                }
            }
            let mut seen = vec![place(m)];
            for _ in 0..4 * (m.last_offset() + 2) {
                let before = (m.anchor(), m.position(), m.caret_level());
                move_horizontal(m, d);
                if (m.anchor(), m.position(), m.caret_level()) == before {
                    break;
                }
                seen.push(place(m));
            }
            seen
        };
        let right = walk(&mut m, first, Direction::Forward);
        let mut left = walk(&mut m, last, Direction::Back);
        left.reverse();
        let places: Vec<usize> = right.iter().map(|p| p.0).collect();
        let mut unique = places.clone();
        unique.dedup();
        if right != left {
            broken.push(format!("1 {source}: right {right:?} left {left:?}"));
        } else if unique != stops {
            broken.push(format!(
                "1 {source}: the walk visits {unique:?}, the stops are {stops:?}"
            ));
        }
        let g = m.geometry.clone().expect("laid out");
        let caret = |offset: usize, level: usize| {
            let c = g.stops[offset].clone().expect("a stop has its caret");
            match &c.levels {
                Some(levels) => levels[level.min(levels.len() - 1)].clone(),
                None => c,
            }
        };
        // 2. and 3.
        for pair in right.windows(2) {
            let (a, b) = (caret(pair[0].0, pair[0].1), caret(pair[1].0, pair[1].1));
            let same_slot = slot_of(&m.tree, m.at(pair[0].0).expect("an atom"))
                == slot_of(&m.tree, m.at(pair[1].0).expect("an atom"));
            if same_slot && b.x < a.x && pair[0].0 != pair[1].0 {
                broken.push(format!(
                    "2 {source}: x goes back from {:?} to {:?}",
                    pair[0], pair[1]
                ));
            }
            if a.x == b.x
                && a.top == b.top
                && a.bottom == b.bottom
                && a.region == b.region
                && a.underline == b.underline
            {
                broken.push(format!(
                    "3 {source}: no visible move from {:?} to {:?}",
                    pair[0], pair[1]
                ));
            }
        }
        // 6. clicks at the middle of every caret bar (24 px, 150 %)
        let px = 24.0 / TEN_PT;
        let frame = Frame {
            left: 0.0,
            baseline_top: g.height * px,
            px_per_sp: px,
            band_top: 0.0,
            band_bottom: (g.height + g.depth) * px,
            scale: 1.5,
            font_px: 24.0,
        };
        for &stop in &stops {
            let c = caret(stop, 0);
            let (x, y) = (
                if c.empty.is_some() {
                    c.x + 0.5 / px
                } else {
                    c.x
                } * px,
                frame.baseline_top + (c.top + c.bottom) / 2.0 * px,
            );
            let Some(hit) = hit_test(&m, &frame, x, y) else {
                broken.push(format!("6 {source}: no stop at the caret of {stop}"));
                continue;
            };
            let h = caret(hit, 0);
            if hit != stop && (h.x - c.x).abs() * px * 1.5 > 1.0 {
                broken.push(format!(
                    "6 {source}: a click at the caret of {stop} gives {hit}"
                ));
            }
        }
        // 8. the empty slots' carets
        for &stop in &stops {
            let c = caret(stop, 0);
            if let Some(p) = c.empty {
                let mk = g.markers[&p];
                if c.x != mk.x0 || c.top != mk.y0 || c.bottom != mk.y1 {
                    broken.push(format!(
                        "8 {source}: the caret of {stop} does not touch its marker"
                    ));
                }
            }
        }
    }
    let count = |k: &str| broken.iter().filter(|b| b.starts_with(k)).count();
    eprintln!(
        "{checked} formulas checked; violations: 1: {}, 2: {}, 3: {}, 6: {}, 8: {}",
        count("1 "),
        count("2 "),
        count("3 "),
        count("6 "),
        count("8 ")
    );
    // today's editor breaks some of them; the port keeps its behaviour until the owner decides (the list)
    let known: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../testing/corpus/editing/invariant-exceptions.json"),
        )
        .expect("the exceptions"),
    )
    .expect("JSON");
    let known: Vec<&str> = known["violations"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    let new: Vec<&String> = broken
        .iter()
        .filter(|b| !known.contains(&b.as_str()))
        .collect();
    let gone: Vec<&&str> = known
        .iter()
        .filter(|k| !broken.iter().any(|b| b == **k))
        .collect();
    for b in &new {
        eprintln!("  new: {b}");
    }
    for k in &gone {
        eprintln!("  no longer broken (remove it from the list): {k}");
    }
    assert!(
        new.is_empty() && gone.is_empty(),
        "{} new violations, {} gone",
        new.len(),
        gone.len()
    );
}
