//! Copy and paste against today's editor: the copies and pastes recorded from the TypeScript editor page
//! (testing/corpus/editing/clipboard.jsonl, recorded from the TypeScript editor before its removal) give the same clipboard
//! (text for other programs, LaTeX, rows) and the same rows after a paste. Only while the editor moves to Rust.

mod common;

use common::key_of;
use editing::rows::{Pasted, Rows};
use serde_json::Value;
use std::path::PathBuf;
use typeset::render::EngineSvgOptions;

/// The formula as the editor page opened it (its row keeps the LaTeX as written), the caret where the page had it.
fn start(latex: &str, v: &Value) -> Rows {
    let (anchor, position) = (
        v[0][0][1].as_u64().expect("anchor") as usize,
        v[0][0][2].as_u64().expect("position") as usize,
    );
    let mut r = Rows::new(latex, EngineSvgOptions::default()).expect("a corpus formula");
    r.rows[0].editor.model.set_selection(anchor, position);
    r
}

/// LaTeX as the formula it reads as: parsed, then written out with every command expanded (two spellings of one
/// formula compare equal).
fn formula(latex: &str) -> String {
    use typeset::parse::serialize::{serialize_atoms, ToLatexOptions};
    let Ok(m) = editing::Model::from_latex(latex, Default::default()) else {
        return format!("unreadable {latex}");
    };
    let options = ToLatexOptions {
        expand_macro: true,
        ..ToLatexOptions::new("math")
    };
    serialize_atoms(&m.tree, &[m.root], &options)
}

fn rows_of(r: &Rows) -> Vec<String> {
    r.rows.iter().map(|row| row.editor.model.latex()).collect()
}

fn want_rows(v: &Value) -> Vec<String> {
    v[0].as_array()
        .expect("rows")
        .iter()
        .map(|row| row[0].as_str().expect("LaTeX").to_string())
        .collect()
}

#[test]
fn copies_and_pastes_give_what_today_s_editor_gave() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/editing/clipboard.jsonl");
    let text = std::fs::read_to_string(&path).expect("the recorded copies and pastes");
    let known: Value = serde_json::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../testing/corpus/editing/clipboard-known-differences.json"),
        )
        .expect("the known differences"),
    )
    .expect("JSON");
    let known = known["cases"].as_object().expect("cases");
    let mut differing: Vec<(String, String)> = Vec::new();
    let mut total = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let w: Value = serde_json::from_str(line).expect("JSON");
        total += 1;
        let mut r = start(w["latex"].as_str().expect("LaTeX"), &w["start"]);
        match w["kind"].as_str().expect("a kind") {
            "copy" => {
                let keys: Vec<&str> = w["keys"]
                    .as_array()
                    .expect("keys")
                    .iter()
                    .map(|k| k.as_str().expect("a key"))
                    .collect();
                for k in &keys {
                    let (key, m) = key_of(k);
                    r.key(key, m);
                }
                let id = format!(
                    "copy {} {}",
                    w["latex"].as_str().expect("LaTeX"),
                    keys.join(" ")
                );
                let c = r.copy();
                let copied = &w["copied"];
                // the LaTeX and the rows as the formulas they read as (the editor reads them back)
                let rows = |json: &str| -> Vec<String> {
                    serde_json::from_str::<Value>(json).map_or_else(
                        |_| Vec::new(),
                        |v| {
                            v["lines"]
                                .as_array()
                                .map(|l| {
                                    l.iter()
                                        .map(|x| formula(x.as_str().unwrap_or("")))
                                        .collect()
                                })
                                .unwrap_or_default()
                        },
                    )
                };
                let got = (
                    c.text.clone(),
                    formula(&c.latex.clone().unwrap_or_default()),
                    rows(&c.rows.clone().unwrap_or_default()),
                );
                let want = (
                    copied["text"].as_str().expect("text").to_string(),
                    formula(copied["latex"].as_str().expect("LaTeX")),
                    rows(copied["rows"].as_str().expect("rows")),
                );
                if got != want {
                    differing.push((
                        id.clone(),
                        format!("{id}:\n    got  {got:?}\n    want {want:?}"),
                    ));
                }
            }
            _ => {
                let pasted = w["text"].as_str().expect("text");
                let id = format!("paste {pasted}");
                r.paste(Pasted {
                    text: Some(pasted),
                    ..Pasted::default()
                });
                // the rows as the formulas they read as
                let read = |rows: Vec<String>| -> Vec<String> {
                    rows.iter().map(|l| formula(l)).collect()
                };
                let (got, want) = (read(rows_of(&r)), read(want_rows(&w["state"])));
                if got != want {
                    differing.push((
                        id.clone(),
                        format!("{id}:\n    got  {got:?}\n    want {want:?}"),
                    ));
                }
            }
        }
    }
    let unexpected: Vec<&String> = differing
        .iter()
        .filter(|(id, _)| !known.contains_key(id))
        .map(|(_, d)| d)
        .collect();
    let stale: Vec<&String> = known
        .keys()
        .filter(|k| !differing.iter().any(|(id, _)| id == *k))
        .collect();
    eprintln!("{total} copies and pastes, {} differ", differing.len());
    for d in unexpected.iter().take(40) {
        eprintln!("  {d}");
    }
    assert!(
        stale.is_empty(),
        "listed as known differences but giving what was recorded: {stale:?}"
    );
    assert!(unexpected.is_empty(), "{} differ", unexpected.len());
}
