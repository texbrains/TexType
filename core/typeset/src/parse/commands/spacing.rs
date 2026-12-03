//! The spacing commands. Ported from ui/kernel/src/kernel/latex-commands/symbols.ts (its symbols are entries of
//! crate::commands).

use crate::parse::atoms::{new_spacing, CreateOptions};
use crate::parse::registry::{Function, Registry};

fn spacing() -> Function {
    Function::new().create_atom(|p, o| {
        new_spacing(
            &mut p.tree,
            CreateOptions {
                mode: Some(o.mode),
                command: Some(o.command),
                style: Some(o.style),
                args: Some(o.args),
            },
            None,
            false,
        )
    })
}

/// Register the spacing commands of symbols.ts, in its order (its symbols are entries of crate::commands).
pub fn register(r: &mut Registry) {
    r.define_function(
        &[
            "!", ",", ":", ";", ">", "enskip", "enspace", "quad", "qquad",
        ],
        "",
        spacing(),
    );
    r.define_function(&["space"], "", spacing());
}
