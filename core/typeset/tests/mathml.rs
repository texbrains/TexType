//! The command table's MathML (docs/MATHML.md): every entry the engine draws reaches Word. The comparison of the
//! Word and MathType equations with the frozen results is core/convert/tests/mathml.rs.

use typeset::commands::{self, Mode, What};
use typeset::mathml::latex_to_mathml;
use typeset::render::{layout_formula, EngineSvgOptions};

/// A formula that uses an entry: its name with an `x` for each mandatory argument, or the environment around `x`.
fn sample(c: &commands::Command) -> String {
    let name = c.names[0];
    if let What::Environment(_) = c.what {
        return format!("\\begin{{{name}}}x\\end{{{name}}}");
    }
    let mandatory = c
        .args
        .split_whitespace()
        .filter(|a| a.starts_with('m') || a.starts_with('g'))
        .count();
    let prefix = if matches!(c.what, What::Character(_)) {
        ""
    } else {
        "\\"
    };
    format!("{prefix}{name}{}", "{x}".repeat(mandatory))
}

#[test]
fn a_command_only_the_recorded_data_draws_has_its_mathml() {
    let missing: Vec<&str> = commands::all()
        .filter(|c| matches!(c.what, What::Recorded) && c.mathml.is_none())
        .map(|c| c.names[0])
        .collect();
    assert!(missing.is_empty(), "no MathML for {missing:?}");
}

#[test]
fn every_entry_the_engine_draws_becomes_mathml_with_content() {
    let mut failures = Vec::new();
    let mut drawn = 0;
    // `\the` shows a register's value, which a sample does not set
    let register =
        |c: &commands::Command| matches!(c.what, What::Structure(commands::Structure::Register));
    for c in commands::all().filter(|c| c.mode != Mode::Text && !register(c)) {
        let latex = sample(c);
        for display in [false, true] {
            let opts = EngineSvgOptions {
                display_mode: display,
                ..Default::default()
            };
            let Ok(laid) = layout_formula(&latex, &opts) else {
                continue;
            };
            drawn += 1;
            match latex_to_mathml(&latex, &opts) {
                Ok(mathml) => {
                    let has_token = ["<mi", "<mo", "<mn", "<mtext", "<mspace"]
                        .iter()
                        .any(|t| mathml.contains(t));
                    if !laid.glyphs.is_empty() && !has_token {
                        failures.push(format!("{latex}: drawn, but no token in {mathml}"));
                    }
                }
                Err(e) => failures.push(format!("{latex}: drawn, but {e}")),
            }
        }
    }
    assert!(drawn > 1500, "only {drawn} samples drawn");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_tilde_in_text_is_a_no_break_space() {
    let opts = EngineSvgOptions::default();
    let mathml = latex_to_mathml(r"\text{a~~b}", &opts).unwrap();
    assert!(mathml.contains("<mtext>a\u{a0}\u{a0}b</mtext>"), "{mathml}");
    let laid = layout_formula(r"\text{a~b}", &opts).unwrap();
    assert!(laid.glyphs.iter().all(|g| g.ch != '~' as i64));
}

#[test]
fn a_cell_written_empty_at_a_row_end_is_a_cell() {
    let opts = EngineSvgOptions::default();
    let mathml = latex_to_mathml(r"\begin{matrix}a&\end{matrix}", &opts).unwrap();
    assert!(
        mathml.contains("<mtd><mi>a</mi></mtd><mtd></mtd>"),
        "{mathml}"
    );
}
