//! Formulas for MathType's own import (the kit's symbols-run.ps1): rows {id, latex, display, mathml}, one per line.
//! Without formulas: every math symbol of the command table as a formula of its own, the id `symbol-NNN` (names
//! such as `|` are no file names); with formulas: those, the id `<prefix>-NNN`.
//!   cargo run -p convert --example mathtype_symbol_inputs -- target/symbols-inputs.jsonl
//!   cargo run -p convert --example mathtype_symbol_inputs -- target/fences-inputs.jsonl fence "\lfloor x\rfloor" ...

use typeset::commands::{all, Mode, What};
use typeset::mathml::latex_to_mathml;
use typeset::render::EngineSvgOptions;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (path, rest) = args.split_first().expect("the output file");
    let (prefix, formulas): (&str, Vec<String>) = match rest.split_first() {
        Some((prefix, formulas)) => (prefix, formulas.to_vec()),
        None => (
            "symbol",
            all()
                .filter(|c| matches!(c.what, What::Symbol(_)) && c.mode != Mode::Text)
                .map(|c| format!("\\{}", c.names[0]))
                .collect(),
        ),
    };
    let mut out = String::new();
    for latex in formulas {
        let Ok(mathml) = latex_to_mathml(&latex, &EngineSvgOptions::default()) else {
            eprintln!("no MathML: {latex}");
            continue;
        };
        let row = serde_json::json!({
            "id": format!("{prefix}-{:03}", out.lines().count()),
            "latex": latex,
            "display": false,
            "mathml": mathml,
        });
        out.push_str(&row.to_string());
        out.push('\n');
    }
    std::fs::write(path, out).expect("the output file is written");
}
