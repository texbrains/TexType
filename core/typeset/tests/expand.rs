//! The compatibility-macro expansion against the TypeScript one: every source in
//! target/typeset-compare/expand.jsonl (written by `node tools/typeset-compare/expand.ts` from the repository root)
//! must come out byte-identical, on the layout path (`out`) and with nothing kept (`bare`).

use std::collections::HashSet;
use std::path::PathBuf;

fn compare_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/typeset-compare")
}

#[test]
fn expansion_matches_typescript() {
    let path = compare_dir().join("expand.jsonl");
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!(
            "skipped: {} is missing (run node tools/typeset-compare/expand.ts)",
            path.display()
        );
        return;
    };
    let nothing = HashSet::new();
    let mut failures = Vec::new();
    let mut count = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let row: serde_json::Value = serde_json::from_str(line).expect("a JSON line");
        let source = row["source"].as_str().expect("source");
        count += 1;
        let out = typeset::expand::for_layout(source);
        if out != row["out"].as_str().expect("out") {
            failures.push(format!(
                "layout {source:?}\n  want {:?}\n  got  {out:?}",
                row["out"]
            ));
        }
        let bare = typeset::expand::compatibility_macros(source, &nothing);
        if bare != row["bare"].as_str().expect("bare") {
            failures.push(format!(
                "bare {source:?}\n  want {:?}\n  got  {bare:?}",
                row["bare"]
            ));
        }
    }
    println!("{count} sources compared");
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures
            .iter()
            .take(30)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn package_commands_match_typescript() {
    let path = compare_dir().join("expand-package-commands.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!(
            "skipped: {} is missing (run node tools/typeset-compare/expand.ts)",
            path.display()
        );
        return;
    };
    let mut want: Vec<String> = serde_json::from_str(&text).expect("a JSON list");
    // the names come from the command table, in its order
    let mut got: Vec<String> = typeset::expand::package_commands()
        .iter()
        .map(|name| name.to_string())
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want);
}
