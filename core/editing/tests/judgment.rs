//! The input judgment equals the TypeScript editor's (tools/typeset-compare/judgment-record.mjs ->
//! testing/corpus/editing/judgment.jsonl): every recorded formula with each option set, and the escape at the caret.

use editing::judgment::{apply, escape_word_at_end, Options};
use serde_json::Value;

fn option_sets() -> [Options; 6] {
    let typed = Options {
        upright: true,
        typed: true,
        ..Options::default()
    };
    [
        typed,
        Options {
            defer_letter_runs: true,
            ..typed
        },
        Options {
            revert: true,
            ..typed
        },
        Options {
            upright: true,
            ..Options::default()
        },
        Options {
            escapes: true,
            ..typed
        },
        Options {
            escapes: true,
            typed: true,
            ..Options::default()
        },
    ]
}

#[test]
fn the_judgment_equals_the_typescript_editor_s() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/corpus/editing/judgment.jsonl"
    );
    let text = std::fs::read_to_string(path).expect("the recorded judgments");
    let mut differ = 0;
    let mut total = 0;
    for line in text.lines() {
        let r: Value = serde_json::from_str(line).expect("a JSON line");
        let source = r["source"].as_str().expect("a source");
        for (i, options) in option_sets().into_iter().enumerate() {
            total += 1;
            let want = r["results"][i].as_str().expect("a result");
            let got = apply(source, options);
            if got != want {
                differ += 1;
                if differ <= 30 {
                    eprintln!("  [{i}] {source:?}: {got:?} vs {want:?}");
                }
            }
        }
        let letters = r["letters"].as_str().expect("letters");
        if !letters.is_empty() {
            total += 1;
            let after_number = {
                let s: Vec<char> = source.chars().collect();
                let n = letters.chars().count();
                let before = &s[..s.len() - n];
                let b: Vec<&char> = before.iter().rev().take(2).collect();
                b.first().is_some_and(|c| c.is_ascii_digit())
                    || (b.first() == Some(&&' ') && b.get(1).is_some_and(|c| c.is_ascii_digit()))
            };
            let got = escape_word_at_end(letters, after_number);
            let want = r["escape"].as_object().map(|e| {
                (
                    e["length"].as_u64().expect("a length") as usize,
                    e["latex"].as_str().expect("LaTeX").to_string(),
                )
            });
            if got != want {
                differ += 1;
                if differ <= 30 {
                    eprintln!("  escape {letters:?}: {got:?} vs {want:?}");
                }
            }
        }
    }
    assert_eq!(differ, 0, "{differ} of {total} judgments differ");
}
