//! Macros: the table's defined commands (crate::commands, What::Defined) as the parser reads them, and the
//! normalization of user macros. Ported from normalizeMacroDictionary of
//! ui/kernel/src/kernel/latex-commands/definitions-utils.ts.

use std::collections::HashMap;

use super::types::MacroDefinition;

/// Macros by name (without the backslash).
pub type MacroDictionary = HashMap<String, MacroDefinition>;

/// The table's defined command of a name (without the backslash) as a macro: its body, its arguments (a last
/// `g` of the signature is optional: the body without it), expand, captureSelection.
pub fn default_macro(name: &str) -> Option<MacroDefinition> {
    let (signature, d) = crate::commands::defined_of(name)?;
    Some(MacroDefinition {
        def: d.body.into(),
        args: Some(signature.split_whitespace().count()),
        capture_selection: Some(d.capture),
        expand: Some(d.expand),
        def_without_last_argument: d.without_last.map(str::to_string),
        inline: d.inline,
    })
}

/// A macro given as a definition string: its argument count is the highest `#n` not preceded by `\`
/// (normalizeMacroDefinition).
pub fn normalize_macro_definition(def: &str) -> MacroDefinition {
    let mut arg_count = 0;
    for n in 1..=9u8 {
        let b = def.as_bytes();
        let found = (0..b.len().saturating_sub(1))
            .any(|i| b[i] == b'#' && b[i + 1] == b'0' + n && (i == 0 || b[i - 1] != b'\\'));
        if found {
            arg_count = n as usize;
        }
    }
    MacroDefinition {
        def: def.into(),
        args: Some(arg_count),
        capture_selection: Some(true),
        expand: Some(true),
        def_without_last_argument: None,
        inline: false,
    }
}

/// User macros (name -> definition string) normalized.
pub fn normalize_macro_dictionary(macros: &HashMap<String, String>) -> MacroDictionary {
    macros
        .iter()
        .map(|(k, v)| (k.clone(), normalize_macro_definition(v)))
        .collect()
}
