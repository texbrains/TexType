//! TexType's compatibility macros: the LaTeX a user writes rewritten into the commands the parser knows, before it
//! reads the formula. In and out: LaTeX source -> LaTeX source. Ported from
//! expandKernelMathLiveCompatibilityMacros (ui/kernel/src/latex/kernel-macros.ts) and the \braket rewrite it runs
//! first (compatibility.ts); the output matches it byte for byte, except where the TypeScript cuts a character
//! outside the BMP in half (a one-character argument read from UTF-16): here such a character stays whole.

mod braket;
mod macros;
mod scan;
mod table;

use std::collections::HashSet;
use std::sync::OnceLock;

/// The source with TexType's compatibility macros expanded; the commands in `keep` are left as they are.
pub fn compatibility_macros(text: &str, keep: &HashSet<String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    if keep.contains("braket") {
        return macros::expand(&chars, keep, 0);
    }
    let normalized: Vec<char> = braket::normalize(&chars).chars().collect();
    macros::expand(&normalized, keep, 0)
}

/// The commands the parser reads with their packages' own arguments (siunitx, physics, braket.sty and bbm.sty):
/// the names of the command table's entries that have a package reading, in table order.
pub fn package_commands() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        crate::commands::all()
            .filter(|c| {
                c.forms()
                    .any(|(_, what)| matches!(what, crate::commands::What::Read(_)))
            })
            .flat_map(|c| c.names.iter().copied())
            .collect()
    })
}

/// `package_commands` as a set, to extend with a caller's own macro names.
pub fn package_command_set() -> HashSet<String> {
    package_commands()
        .iter()
        .map(|name| name.to_string())
        .collect()
}

/// The source the layout reads: the compatibility macros expanded, the package commands kept for the kernel.
/// (The custom-symbol expansion the TypeScript runs afterwards is a separate step, not done here.)
pub fn for_layout(text: &str) -> String {
    static KEEP: OnceLock<HashSet<String>> = OnceLock::new();
    compatibility_macros(text, KEEP.get_or_init(package_command_set))
}
