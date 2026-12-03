//! The pictures the app puts into documents, for every LaTeX comparison case, in both font profiles: each must be
//! exactly the stored SVG (testing/corpus/tex-layout/svg-*.jsonl), as ui/kernel/test/svg.test.mjs checks the
//! TypeScript engine. Set TYPESET_PICTURES_SHOW=n to print the first n differences.

mod common;

use serde_json::Value;
use typeset::render::{render_engine_svg, ChineseFont, EngineSvgOptions, LetterFont};

fn corpus() -> std::path::PathBuf {
    common::repo().join("testing/corpus/tex-layout")
}

fn stored(name: &str) -> Vec<Value> {
    let text = std::fs::read_to_string(corpus().join(name)).expect("stored pictures");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("json line"))
        .collect()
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

/// Whether the drawing of `source` is the stored one; the difference otherwise.
fn compare(source: &str, display: bool, letter: LetterFont, want: &Value) -> Result<(), String> {
    match render_engine_svg(source, &options(display, letter)) {
        Ok(r) => {
            if let Some(e) = want.get("error") {
                return Err(format!("drawn, but the stored picture is the error {e}"));
            }
            let num = |k: &str| want[k].as_f64();
            let missing: Vec<&str> = want["missing"]
                .as_array()
                .map_or(Vec::new(), |m| m.iter().filter_map(Value::as_str).collect());
            let mut diffs = Vec::new();
            if Some(r.body.as_str()) != want["body"].as_str() {
                let w = want["body"].as_str().unwrap_or("");
                let at = r
                    .body
                    .bytes()
                    .zip(w.bytes())
                    .position(|(a, b)| a != b)
                    .unwrap_or(r.body.len().min(w.len()));
                let from = at.saturating_sub(60);
                diffs.push(format!(
                    "body differs at {at}:\n   got  …{}…\n   want …{}…",
                    &r.body[from.min(r.body.len())..(at + 80).min(r.body.len())],
                    &w[from.min(w.len())..(at + 80).min(w.len())]
                ));
            }
            for (k, v) in [
                ("left", r.left),
                ("right", r.right),
                ("ascent", r.ascent),
                ("descent", r.descent),
            ] {
                if num(k) != Some(v) {
                    diffs.push(format!("{k}: got {v}, want {:?}", num(k)));
                }
            }
            if r.missing.iter().map(String::as_str).collect::<Vec<_>>() != missing {
                diffs.push(format!("missing: got {:?}, want {missing:?}", r.missing));
            }
            if diffs.is_empty() {
                Ok(())
            } else {
                Err(diffs.join("\n  "))
            }
        }
        Err(e) => match want["error"].as_str() {
            Some(w) if w == e => Ok(()),
            Some(w) => Err(format!("error {e:?}, want {w:?}")),
            None => Err(format!("error {e:?}, want a picture")),
        },
    }
}

fn check(name: &str, cases: Option<&str>, letter: LetterFont) {
    let show: usize = std::env::var("TYPESET_PICTURES_SHOW")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let lines = stored(name);
    let mut changed = Vec::new();
    for want in &lines {
        let (source, style, label) = match cases {
            Some(dir) => {
                let file = want["file"].as_str().expect("file");
                let c: Value = serde_json::from_str(
                    &std::fs::read_to_string(corpus().join(dir).join(file)).expect("case"),
                )
                .expect("case json");
                (
                    c["source"].as_str().unwrap_or("").to_string(),
                    c["style"].as_str().unwrap_or("").to_string(),
                    file.to_string(),
                )
            }
            None => {
                let s = want["source"].as_str().unwrap_or("").to_string();
                let st = want["style"].as_str().unwrap_or("").to_string();
                let label = format!("{st} {s}");
                (s, st, label)
            }
        };
        if let Err(d) = compare(&source, style == "display", letter, want) {
            if changed.len() < show {
                eprintln!("{label}: {source}\n  {d}");
            }
            changed.push(label);
        }
    }
    eprintln!(
        "{name}: {} of {} pictures drawn unchanged",
        lines.len() - changed.len(),
        lines.len()
    );
    assert!(
        changed.is_empty(),
        "{} pictures changed: {:?}",
        changed.len(),
        &changed[..changed.len().min(40)]
    );
}

#[test]
fn every_stored_picture_is_drawn_unchanged_computer_modern() {
    check("svg-cm.jsonl", Some("cases"), LetterFont::Katex);
}

#[test]
fn every_stored_picture_is_drawn_unchanged_newtx() {
    check(
        "svg-ntx.jsonl",
        Some("profiles/ntx/cases"),
        LetterFont::Times,
    );
}

#[test]
fn chemical_formulas_are_drawn_unchanged() {
    check("svg-mhchem.jsonl", None, LetterFont::Katex);
}

/// The parser comparison formulas and a few more, drawn by the TypeScript engine in both profiles
/// (target/typeset-compare/pictures-extra.jsonl, written by tools/typeset-compare/pictures-extra.ts; skipped when
/// absent). Only while the engine moves to Rust.
#[test]
fn extra_pictures_match_the_typescript_engine() {
    let path = common::repo().join("target/typeset-compare/pictures-extra.jsonl");
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("skipped: run node tools/typeset-compare/pictures-extra.ts first");
        return;
    };
    let show: usize = std::env::var("TYPESET_PICTURES_SHOW")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut changed = Vec::new();
    let mut count = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let want: Value = serde_json::from_str(line).expect("json line");
        let letter = if want["letter"] == "times" {
            LetterFont::Times
        } else {
            LetterFont::Katex
        };
        let source = want["source"].as_str().unwrap_or("");
        let display = want["style"] == "display";
        count += 1;
        if let Err(d) = compare(source, display, letter, &want) {
            if changed.len() < show {
                eprintln!("{} {} {source}\n  {d}", want["letter"], want["style"]);
            }
            changed.push(format!("{} {} {source}", want["letter"], want["style"]));
        }
    }
    eprintln!(
        "pictures-extra: {} of {count} pictures drawn as the TypeScript engine draws them",
        count - changed.len()
    );
    assert!(
        changed.is_empty(),
        "{} pictures differ: {:?}",
        changed.len(),
        &changed[..changed.len().min(40)]
    );
}

/// What the caller gets for a formula the engine cannot draw: an mhchem argument with no TeX (the original's
/// thrown pair, as String() writes it) and an unknown command.
#[test]
fn unusable_formulas_are_rejected_as_the_original_rejects_them() {
    let o = options(true, LetterFont::Katex);
    assert_eq!(
        render_engine_svg("\\ce{A\\bond{x}B}", &o).err().as_deref(),
        Some("MhchemBugT,mhchem bug T. Please report.")
    );
    assert_eq!(
        render_engine_svg("x+\\foo", &o).err().as_deref(),
        Some("Unsupported LaTeX: \\foo")
    );
}

/// Characters the TeX fonts lack are measured by the app's hook and drawn as text in the formula's Chinese font;
/// without a hook they are left out, as in the TypeScript tests.
#[test]
fn chinese_text_is_measured_by_the_apps_hook() {
    let o = options(true, LetterFont::Katex);
    let without = render_engine_svg("\\text{中}", &o).expect("drawn");
    assert!(!without.body.contains("<text"));
    typeset::render::set_native_measure(Some(std::rc::Rc::new(
        |_family: &str, _text: &str, _style: &str| {
            Some(typeset::tfm::NativeMetrics {
                width: 1.0,
                ascent: 0.8,
                descent: 0.2,
                italic: 0.0,
                left: 0.0,
            })
        },
    )));
    let o = EngineSvgOptions {
        chinese: ChineseFont::Songti,
        ..o
    };
    let with = render_engine_svg("\\text{中}", &o).expect("drawn");
    assert!(
        with.body.contains("<text") && with.body.contains("SimSun") && with.body.contains('中'),
        "{}",
        with.body
    );
    typeset::render::set_native_measure(None);
}
