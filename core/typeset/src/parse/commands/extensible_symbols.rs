//! Horizontally stretchy symbols over or under a body (\overrightarrow, \underbrace) and arrows with labels
//! (\xrightarrow). Ported from ui/kernel/src/kernel/latex-commands/extensible-symbols.ts.

use super::functions::{arg, name};
use crate::parse::atoms::{new_overunder, OverunderOptions};
use crate::parse::registry::{CreateAtomOptions, Function, Registry};
use crate::parse::serialize::{branch_to_latex, supsub_to_latex};
use crate::parse::types::{BranchName, Limits};

/// The options of a stretchy symbol over or under the body; its picture is named after the command.
fn stretchy(o: &CreateAtomOptions, box_type: &str) -> OverunderOptions {
    OverunderOptions {
        mode: Some(o.mode),
        command: Some(o.command.clone()),
        style: Some(o.style.clone()),
        body: Some(arg(o, 0)),
        skip_boundary: Some(false),
        supsub_placement: Some(Limits::OverUnder),
        padded_body: Some(true),
        box_type: Some(box_type.into()),
        ..Default::default()
    }
}

fn over(box_type: &'static str) -> Function {
    Function::new().create_atom(move |p, o| {
        let svg = Some(name(&o.command).to_string());
        new_overunder(
            &mut p.tree,
            OverunderOptions {
                svg_above: svg,
                ..stretchy(&o, box_type)
            },
        )
    })
}

fn under(box_type: &'static str) -> Function {
    Function::new().create_atom(move |p, o| {
        let svg = Some(name(&o.command).to_string());
        new_overunder(
            &mut p.tree,
            OverunderOptions {
                svg_below: svg,
                ..stretchy(&o, box_type)
            },
        )
    })
}

/// Register this file's definitions.
pub fn register(r: &mut Registry) {
    r.define_function(
        &[
            "overrightarrow",
            "overleftarrow",
            "Overrightarrow",
            "overleftharpoon",
            "overrightharpoon",
            "overleftrightarrow",
            "overlinesegment",
            "overgroup",
        ],
        "{:auto}",
        over("rel"),
    );
    r.define_function(&["overbrace"], "{:auto}", over("ord"));

    r.define_function(
        &[
            "underrightarrow",
            "underleftarrow",
            "underleftrightarrow",
            "underlinesegment",
            "undergroup",
        ],
        "{:auto}",
        under("rel"),
    );
    r.define_function(&["underbrace"], "{:auto}", under("ord"));

    // \longrightarrow, \longleftarrow and \longleftrightarrow are LaTeX's symbols (symbols.rs), without argument;
    // mhchem's, mathtools' and extarrows' arrows
    r.define_function(
        &[
            "xrightarrow",
            "xleftarrow",
            "xRightarrow",
            "xLeftarrow",
            "xleftharpoonup",
            "xleftharpoondown",
            "xrightharpoonup",
            "xrightharpoondown",
            "xlongequal",
            "xtwoheadleftarrow",
            "xtwoheadrightarrow",
            "xleftrightarrow",
            "xLeftrightarrow",
            "xrightleftharpoons",
            "longrightleftharpoons",
            "xleftrightharpoons",
            "xhookleftarrow",
            "xhookrightarrow",
            "xmapsto",
            "xtofrom",
            "xleftrightarrows",
            "longleftrightarrows",
            "xRightleftharpoons",
            "longRightleftharpoons",
            "xLeftrightharpoons",
            "longLeftrightharpoons",
            "xlongrightarrow",
            "xlongleftarrow",
            "xLongrightarrow",
            "xLongleftarrow",
            "xlongleftrightarrow",
            "xLongleftrightarrow",
        ],
        "[:auto]{:auto}",
        Function::new()
            .create_atom(|p, o| {
                // the label above may be left out (\xtofrom)
                let above = arg(&o, 1);
                let above = (!above.is_empty()).then_some(above);
                new_overunder(
                    &mut p.tree,
                    OverunderOptions {
                        mode: Some(o.mode),
                        command: Some(o.command.clone()),
                        style: Some(o.style.clone()),
                        svg_body: Some(name(&o.command).to_string()),
                        above,
                        below: Some(arg(&o, 0)),
                        skip_boundary: Some(false),
                        supsub_placement: Some(Limits::OverUnder),
                        padded_body: Some(true),
                        padded_labels: Some(true),
                        box_type: Some("rel".into()),
                        ..Default::default()
                    },
                )
            })
            .serialize(|tree, id, options| {
                let below = if tree.has_empty_branch(id, BranchName::Below) {
                    String::new()
                } else {
                    format!(
                        "[{}]",
                        branch_to_latex(tree, id, BranchName::Below, options)
                    )
                };
                format!(
                    "{}{below}{{{}}}{}",
                    tree.atom(id).command,
                    branch_to_latex(tree, id, BranchName::Above, options),
                    supsub_to_latex(tree, id, options)
                )
            }),
    );
}
