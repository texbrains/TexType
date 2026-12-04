//! LaTeX -> Word equations and MathType equations against testing/corpus/mathml/word.jsonl (docs/MATHML.md): today's
//! results, frozen before the Rust writer replaced MathJax. `MATHML_TRUTH_STORE=1` stores the file again from
//! target/mathml-truth/mathjax.jsonl (made by tools/mathml-truth/mathjax.mjs, which keeps MathJax's MathML there for
//! diagnosis). A row: `source`, `latex`, `display`, then `omml` (or `ommlError`) and `mtef` (the MathType equation
//! data, base64, or `mtefError`), or `error` when MathJax refused the formula.

use convert::mathtype::{mtef, write};
use convert::{base64, omml};
use serde_json::{json, Map, Value};

fn path(relative: &str) -> String {
    format!("{}/../../{relative}", env!("CARGO_MANIFEST_DIR"))
}

fn rows(relative: &str) -> Vec<Value> {
    let path = path(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The Word equation and the MathType equation data of a MathML, as the add-ins insert them; each part an error
/// of its own.
fn word(mathml: &str, display: bool) -> (Result<String, String>, Result<String, String>) {
    let omml = omml::mathml_to_omml(mathml);
    let mtef = write::from_mathml(mathml, display).map(|m| base64::encode(&mtef::write(&m)));
    (omml, mtef)
}

/// The root element's start as the OMML writer makes it; stored without it.
const OMML_ROOT: &str = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:mml="http://www.w3.org/1998/Math/MathML" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#;

/// An OMML as stored: without the root's namespace declarations (the same in every row).
fn stored_omml(omml: &str) -> String {
    match omml.strip_prefix(OMML_ROOT) {
        Some(rest) => format!("<m:oMath>{rest}"),
        None => omml.to_string(),
    }
}

#[test]
fn store_truth() {
    if std::env::var("MATHML_TRUTH_STORE").as_deref() != Ok("1") {
        return;
    }
    let mut out = String::new();
    for row in rows("target/mathml-truth/mathjax.jsonl") {
        let mut o = Map::new();
        for key in ["source", "latex", "display"] {
            o.insert(key.into(), row[key].clone());
        }
        match row["mathml"].as_str() {
            Some(mathml) => {
                let (omml, mtef) = word(mathml, row["display"].as_bool().unwrap());
                match omml {
                    Ok(v) => o.insert("omml".into(), json!(stored_omml(&v))),
                    Err(e) => o.insert("ommlError".into(), json!(e)),
                };
                match mtef {
                    Ok(v) => o.insert("mtef".into(), json!(v)),
                    Err(e) => o.insert("mtefError".into(), json!(e)),
                };
            }
            None => {
                o.insert("error".into(), row["error"].clone());
            }
        }
        out.push_str(&serde_json::to_string(&Value::Object(o)).unwrap());
        out.push('\n');
    }
    std::fs::write(path("testing/corpus/mathml/word.jsonl"), out).unwrap();
}

/// The known differences: source -> reason (`meaning`, `fixed`, `accepted`, `refused`, `accepted-shape`: a
/// difference of form only on a stress string, reviewed; or `shape`: a difference of form still to be fixed).
fn differences() -> Vec<(String, String)> {
    let path = path("testing/corpus/mathml/differences.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let value: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    value
        .as_array()
        .expect("differences.json is a list")
        .iter()
        .map(|d| {
            (
                d["source"].as_str().expect("source").to_string(),
                d["reason"].as_str().expect("reason").to_string(),
            )
        })
        .collect()
}

/// How a row compares: identical, or the kind of difference.
fn compare(row: &Value) -> (&'static str, Value) {
    let latex = row["latex"].as_str().unwrap();
    let display = row["display"].as_bool().unwrap();
    let opts = typeset::render::EngineSvgOptions {
        display_mode: display,
        ..Default::default()
    };
    let ours = typeset::mathml::latex_to_mathml(latex, &opts);
    let stored_error = row.get("error").is_some();
    match ours {
        Err(e) if stored_error => ("both-refuse", json!({ "error": e })),
        Err(e) => ("refused", json!({ "error": e })),
        Ok(mathml) => {
            let (omml, mtef) = word(&mathml, display);
            let omml = omml.map(|o| stored_omml(&o));
            let detail = json!({ "mathml": mathml, "omml": omml.clone().unwrap_or_else(|e| format!("ERROR {e}")), "mtef": mtef.clone().unwrap_or_else(|e| format!("ERROR {e}")) });
            if stored_error {
                return ("accepted", detail);
            }
            let same_omml = omml.ok().as_deref() == row["omml"].as_str();
            let same_mtef = match (&mtef, row["mtef"].as_str()) {
                (Ok(m), Some(s)) => m == s,
                (Err(_), None) => true,
                _ => false,
            };
            match (same_omml, same_mtef) {
                (true, true) => ("identical", detail),
                (false, true) => ("omml", detail),
                (true, false) => ("mtef", detail),
                (false, false) => ("both", detail),
            }
        }
    }
}

#[test]
fn rust_mathml_gives_the_frozen_equations() {
    let rows = rows("testing/corpus/mathml/word.jsonl");
    assert!(rows.len() > 3000, "only {} rows", rows.len());
    let listed = differences();
    let mut counts = std::collections::BTreeMap::new();
    let mut unlisted = Vec::new();
    let mut stale = Vec::new();
    let mut report = String::new();
    for row in &rows {
        let source = row["source"].as_str().unwrap();
        let (kind, detail) = compare(row);
        *counts.entry(kind).or_insert(0) += 1;
        let reason = listed
            .iter()
            .find(|(s, _)| s == source)
            .map(|(_, r)| r.as_str());
        let same = matches!(kind, "identical" | "both-refuse");
        match (same, reason) {
            (false, None) => unlisted.push(format!("{source} ({kind})")),
            (true, Some(_)) => stale.push(source.to_string()),
            _ => {}
        }
        if !same {
            let mut r = json!({ "source": source, "kind": kind, "reason": reason, "latex": row["latex"], "display": row["display"] });
            r["new"] = detail;
            r["old"] = json!({ "omml": row["omml"], "mtef": row["mtef"], "error": row["error"] });
            report.push_str(&serde_json::to_string(&r).unwrap());
            report.push('\n');
        }
    }
    if let Ok(file) = std::env::var("MATHML_REPORT") {
        std::fs::write(file, report).unwrap();
    }
    // `shape` rows are differences of form still to be removed (docs/MATHML.md, M2); the others are reviewed
    let shape: Vec<&str> = listed
        .iter()
        .filter(|(_, r)| r == "shape")
        .map(|(s, _)| s.as_str())
        .collect();
    eprintln!("{counts:?}; listed as shape (to be fixed): {}", shape.len());
    assert!(
        shape.is_empty(),
        "{} rows are writer mistakes still (shape): {}",
        shape.len(),
        shape.join(", ")
    );
    assert!(
        unlisted.is_empty() && stale.is_empty(),
        "{} rows differ without a reviewed reason:\n{}\n{} listed rows are identical now: {}",
        unlisted.len(),
        unlisted
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"),
        stale.len(),
        stale.join(", ")
    );
}
