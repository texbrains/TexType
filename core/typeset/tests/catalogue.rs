//! The editor's catalogue: the rows the command table's entries carry (`Command::editor`); every row's template and
//! preview is read and drawn by the editor's engine.

use typeset::commands::catalogue;
use typeset::render::{render_engine_svg, EngineSvgOptions};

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
