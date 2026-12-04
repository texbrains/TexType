//! LaTeX -> Word equations and MathType equations against testing/corpus/mathml/word.jsonl (docs/MATHML.md): every
//! row's result from typeset's MathML, as reviewed and approved. `MATHML_STORE=1` stores the file again from today's
//! results (after a reviewed change). A row: `source`, `latex`, `display`, then `omml` (or `ommlError`) and `mtef`
//! (the MathType equation data, base64, or `mtefError`), or `error` when the engine refuses the formula.
//! (The results of the earlier MathJax path and the reviewed differences are in git history, commit 36a31f9.)

use convert::mathtype::{mtef, write};
use convert::{base64, omml};
use serde_json::{json, Map, Value};

fn path(relative: &str) -> String {
    format!("{}/../../{relative}", env!("CARGO_MANIFEST_DIR"))
}

const STORED: &str = "testing/corpus/mathml/word.jsonl";

fn rows() -> Vec<Value> {
    let path = path(STORED);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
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

/// A row as today's path makes it: the Word equation and the MathType equation data, each with an error of its
/// own, or the engine's error.
fn result(source: &Value, latex: &str, display: bool) -> Value {
    let mut o = Map::new();
    o.insert("source".into(), source.clone());
    o.insert("latex".into(), json!(latex));
    o.insert("display".into(), json!(display));
    let opts = typeset::render::EngineSvgOptions {
        display_mode: display,
        ..Default::default()
    };
    match typeset::mathml::latex_to_mathml(latex, &opts) {
        Ok(mathml) => {
            match omml::mathml_to_omml(&mathml) {
                Ok(v) => o.insert("omml".into(), json!(stored_omml(&v))),
                Err(e) => o.insert("ommlError".into(), json!(e)),
            };
            match write::from_mathml(&mathml, display) {
                Ok(m) => o.insert("mtef".into(), json!(base64::encode(&mtef::write(&m)))),
                Err(e) => o.insert("mtefError".into(), json!(e)),
            };
        }
        Err(e) => {
            o.insert("error".into(), json!(e));
        }
    }
    Value::Object(o)
}

/// The first part of a row that differs: its name and both values.
fn first_difference(got: &Value, want: &Value) -> String {
    for key in ["omml", "ommlError", "mtef", "mtefError", "error"] {
        if got.get(key) != want.get(key) {
            let show = |v: Option<&Value>| {
                let s = v.map_or("(none)".to_string(), Value::to_string);
                s.chars().take(300).collect::<String>()
            };
            return format!(
                "{key}:\n   got  {}\n   want {}",
                show(got.get(key)),
                show(want.get(key))
            );
        }
    }
    String::new()
}

#[test]
fn latex_gives_the_stored_equations() {
    let rows = rows();
    assert!(rows.len() > 3000, "only {} rows", rows.len());
    let store = std::env::var("MATHML_STORE").as_deref() == Ok("1");
    let mut out = String::new();
    let mut differing = Vec::new();
    for row in &rows {
        let got = result(
            &row["source"],
            row["latex"].as_str().unwrap(),
            row["display"].as_bool().unwrap(),
        );
        if &got != row {
            differing.push(format!(
                "{} {}",
                row["source"].as_str().unwrap(),
                first_difference(&got, row)
            ));
        }
        out.push_str(&serde_json::to_string(&got).unwrap());
        out.push('\n');
    }
    if store {
        std::fs::write(path(STORED), out).unwrap();
        eprintln!("stored {} rows, {} changed", rows.len(), differing.len());
        return;
    }
    assert!(
        differing.is_empty(),
        "{} of {} rows differ from {STORED} (MATHML_STORE=1 stores them after review):\n{}",
        differing.len(),
        rows.len(),
        differing
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
