//! The candidates for a typed command rank as today's editor ranks them (testing/corpus/editing/candidates.jsonl,
//! recorded from the TypeScript editor before its removal): for every prefix of every catalogue and table command, given the
//! bare commands today's editor knows (the recording's first line), the list is today's, in its order.

use editing::completion::{suggest, suggest_among, Personal};
use serde_json::Value;

#[test]
fn every_prefix_ranks_as_today_s_editor_ranks_it() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/corpus/editing/candidates.jsonl"
    );
    let text = std::fs::read_to_string(path).expect("the recorded candidates");
    let mut lines = text.lines();
    let head: Value = serde_json::from_str(lines.next().expect("the bare commands")).expect("JSON");
    let natives: Vec<String> = head["natives"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let mut differ: Vec<String> = Vec::new();
    let mut total = 0;
    for line in lines {
        let r: Value = serde_json::from_str(line).expect("a JSON line");
        let prefix = r["prefix"].as_str().expect("a prefix");
        let want: Vec<&str> = r["candidates"]
            .as_array()
            .expect("a list")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let got: Vec<String> = suggest_among(prefix, 6, &natives, &Personal::default(), 0)
            .into_iter()
            .map(|c| c.latex)
            .collect();
        total += 1;
        if got != want {
            differ.push(format!("{prefix}: {got:?}\n    vs {want:?}"));
        }
    }
    for d in differ.iter().take(20) {
        eprintln!("  {d}");
    }
    assert!(
        differ.is_empty(),
        "{} of {total} prefixes differ",
        differ.len()
    );
}

#[test]
fn uses_raise_a_command_among_equally_good_matches() {
    let mut personal = Personal::default();
    let list = |p: &Personal| {
        suggest("\\al", 6, p, 1_000_000)
            .into_iter()
            .map(|c| c.command)
            .collect::<Vec<_>>()
    };
    let before = list(&personal);
    assert_eq!(before[..4], ["\\alpha", "\\aleph", "\\alef", "\\alefsym"]);
    // three recent uses (at most 2 points): above the other prefix matches, not above a better one
    for t in [998_000, 999_000, 999_500] {
        personal.record("mathlive-native:\\alefsym", t);
    }
    assert_eq!(
        list(&personal)[..4],
        ["\\alpha", "\\alefsym", "\\aleph", "\\alef"]
    );
    personal.enabled = false;
    assert_eq!(list(&personal), before);
}

#[test]
fn only_formula_commands_are_offered() {
    let p = Personal::default();
    let offered = |s: &str| -> Vec<String> {
        suggest(s, 24, &p, 0)
            .into_iter()
            .map(|c| c.command)
            .collect()
    };
    // table rules, definitions, LaTeX's pieces: read when pasted, never offered
    for (typed, never) in [
        ("\\hlin", "\\hline"),
        ("\\midr", "\\midrule"),
        ("\\def", "\\def"),
        ("\\newcomm", "\\newcommand"),
        ("\\joinr", "\\joinrel"),
        ("\\bracel", "\\braceld"),
    ] {
        assert!(!offered(typed).contains(&never.to_string()), "{never}");
    }
    // a symbol the table adds is offered
    assert!(offered("\\nBumpe").contains(&"\\nBumpeq".to_string()));
}
