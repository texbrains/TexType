//! The editor's catalogue: the rows the command table's entries carry (`Command::editor`). The catalogue file the
//! TypeScript editor reads (resources/symbols/command-catalogue.json) is generated from them, and every row's template
//! and preview is read and drawn by the editor's engine. TYPESET_CATALOGUE_WRITE=1 writes the file anew.

mod common;

use typeset::commands::catalogue;
use typeset::render::{render_engine_svg, EngineSvgOptions};

fn string(s: &str) -> String {
    serde_json::to_string(s).expect("a string")
}

/// The file as the editor's catalogue has always been written: one-space indents, its keys in this order.
fn catalogue_file() -> String {
    let mut out = String::from("[\n");
    let rows = catalogue();
    for (i, r) in rows.iter().enumerate() {
        out.push_str(" {\n");
        out.push_str(&format!("  \"exact\": {},\n", r.exact));
        for (key, value) in [
            ("id", &r.id),
            ("command", &r.command),
            ("category", &r.tab.key().to_string()),
            ("latex", &r.template),
            ("preview", &r.preview),
            ("name", &r.name),
            ("nameEn", &r.name_en),
        ] {
            out.push_str(&format!("  \"{key}\": {},\n", string(value)));
        }
        out.push_str("  \"words\": [\n");
        let words: Vec<String> = r
            .words
            .iter()
            .map(|w| format!("   {}", string(w)))
            .collect();
        out.push_str(&words.join(",\n"));
        out.push_str("\n  ],\n");
        out.push_str(&format!("  \"priority\": {}\n", r.priority));
        out.push_str(if i + 1 < rows.len() { " },\n" } else { " }\n" });
    }
    out.push_str("]\n");
    out
}

#[test]
fn the_catalogue_file_is_generated_from_the_table() {
    let path = common::repo().join("resources/symbols/command-catalogue.json");
    let generated = catalogue_file();
    if std::env::var("TYPESET_CATALOGUE_WRITE").is_ok_and(|v| v == "1") {
        std::fs::write(&path, &generated).expect("the catalogue file written");
    }
    let file = std::fs::read_to_string(&path).expect("the catalogue file");
    assert!(
        file == generated,
        "the catalogue file is not the table's: TYPESET_CATALOGUE_WRITE=1 writes it"
    );
}

#[test]
fn every_row_has_its_own_id() {
    let rows = catalogue();
    let mut ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    ids.sort_unstable();
    let before = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), before, "two rows share an id");
}

#[test]
fn every_template_and_preview_is_read_and_drawn() {
    let options = EngineSvgOptions::default();
    let failures: Vec<String> = catalogue()
        .iter()
        .flat_map(|r| [(&r.id, &r.template), (&r.id, &r.preview)])
        .filter_map(|(id, latex)| {
            render_engine_svg(latex, &options)
                .err()
                .map(|e| format!("{id}: {latex:?}: {e}"))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} not drawn:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
