//! \ce and \pu: a ChemAtom over the TeX that mhchem writes for the argument (crate::mhchem). Ported from the
//! definition in ui/kernel/src/kernel/latex-commands/mhchem.ts.

use super::functions::arg_str;
use crate::parse::atoms::new_chem;
use crate::parse::parser::ParseLatexOptions;
use crate::parse::registry::{Function, Registry};

/// Register this file's definitions.
pub fn register(r: &mut Registry) {
    r.define_function(
        &["ce", "pu"],
        "{chemformula:balanced-string}",
        Function::new().create_atom(|p, o| {
            let arg = arg_str(&o, 0).unwrap_or("").to_string();
            // The original throws mhchem's error out of the whole parse; here the formula keeps an empty
            // chemical atom and the parser records the error.
            let tex = match crate::mhchem::try_to_tex(&arg, o.command == "\\pu") {
                Ok(tex) => tex,
                Err(e) => {
                    p.on_error("mhchem", Some(e.0));
                    String::new()
                }
            };
            let body = p.parse_latex(&tex, ParseLatexOptions::default());
            new_chem(&mut p.tree, &o.command, &arg, body)
        }),
    );
}
