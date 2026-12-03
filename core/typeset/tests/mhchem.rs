//! mhchem against the TypeScript engine: every argument in target/typeset-compare/mhchem.jsonl (written by
//! tools/typeset-compare/mhchem.ts; skipped when that file is absent) must give the TypeScript engine's TeX exactly,
//! or, where the TypeScript code throws, the same error code (and `to_tex` an empty string). Only while the engine
//! moves to Rust.

use serde_json::Value;
use std::path::Path;
use typeset::mhchem::{to_tex, try_to_tex};

#[test]
fn every_argument_gives_the_typescript_engines_tex() {
    let reference =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/typeset-compare/mhchem.jsonl");
    let Ok(text) = std::fs::read_to_string(&reference) else {
        eprintln!("skipped: run node tools/typeset-compare/mhchem.ts first");
        return;
    };
    let mut count = 0;
    let mut differing = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let v: Value = serde_json::from_str(line).unwrap();
        let arg = v["arg"].as_str().unwrap();
        let pu = v["pu"].as_bool().unwrap();
        let got = try_to_tex(arg, pu);
        let same = match (v["tex"].as_str(), v["error"].as_str()) {
            (Some(tex), _) => got.as_deref() == Ok(tex),
            (None, Some(error)) => {
                got.as_ref().map_err(|e| e.0).err() == Some(error) && to_tex(arg, pu).is_empty()
            }
            _ => panic!("bad line: {line}"),
        };
        if !same {
            differing.push(format!("{line}\n  rust: {got:?}"));
        }
        count += 1;
    }
    assert!(
        differing.is_empty(),
        "{} of {count} arguments differ:\n{}",
        differing.len(),
        differing
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    eprintln!("{count} arguments match");
}
