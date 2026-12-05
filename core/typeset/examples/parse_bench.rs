//! Parse and layout timings for the GPUI performance test's formulas:
//! `cargo run -p typeset --release --example parse_bench`.

use std::time::Instant;
use typeset::parse::{parse_for_layout_with_errors, ParseOptions};
use typeset::render::{layout_formula, EngineSvgOptions};

fn sum(terms: usize) -> String {
    let mut s = String::new();
    for i in 1..=terms {
        if i > 1 {
            s.push_str(" + ");
        }
        s.push_str(&format!("a_{{{i}}} x_{{{i}}}^{{{}}}", i % 7 + 2));
    }
    s
}

fn aligned(rows: usize) -> String {
    let mut s = String::from(r"\begin{aligned}");
    for i in 1..=rows {
        s.push_str(&format!(
            r"f_{{{i}}}(x) &= \frac{{{i}x^{{2}} + {}}}{{x - {i}}} + \begin{{pmatrix}} a_{{{i}}} & b_{{{i}}} \\ c_{{{i}}} & d_{{{i}}} \end{{pmatrix}} \begin{{pmatrix}} x \\ y \end{{pmatrix}} - \sqrt{{x_{{{i}}}^{{2}} + 1}}",
            i + 1
        ));
        if i < rows {
            s.push_str(r" \\ ");
        }
    }
    s.push_str(r"\end{aligned}");
    s
}

/// Median of `runs` timings in ms.
fn median(runs: usize, mut f: impl FnMut()) -> f64 {
    let mut v: Vec<f64> = (0..runs)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn main() {
    let cases = [
        ("short", "x^2+y^2".to_string()),
        (
            "medium",
            r"x_{1,2} = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a} = -\frac{b}{2a} \pm \frac{\sqrt{\Delta}}{2a}".to_string(),
        ),
        ("sum60", sum(60)),
        ("aligned30", aligned(30)),
        ("aligned100", aligned(100)),
    ];
    let popts = ParseOptions::default();
    let lopts = EngineSvgOptions {
        display_mode: true,
        ..EngineSvgOptions::default()
    };
    for (name, latex) in &cases {
        let runs = if latex.len() > 10_000 { 10 } else { 50 };
        let parse = median(runs, || {
            let _ = parse_for_layout_with_errors(latex, &popts);
        });
        let layout = median(runs, || {
            let _ = layout_formula(latex, &lopts);
        });
        let glyphs = layout_formula(latex, &lopts)
            .map(|s| s.glyphs.len())
            .unwrap_or(0);
        println!(
            "{name:11} len {:6} glyphs {glyphs:6} parse {parse:8.3} ms layout {layout:8.3} ms",
            latex.len()
        );
    }
}
