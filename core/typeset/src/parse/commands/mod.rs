//! The function definitions, one file per definitions file of ui/kernel/src/kernel/latex-commands, registered in
//! the order the TypeScript modules registered (latex-commands/definitions.ts): a later definition of a name
//! replaces an earlier one. Symbols and environments are entries of crate::commands.

use super::registry::Registry;

pub mod accents;
pub mod enclose;
pub mod environments;
pub mod extensible_symbols;
pub mod functions;
pub mod kernel_commands;
pub mod kernel_packages;
pub mod kernel_packages_physics;
pub mod kernel_siunitx;
pub mod kernel_xparse;
pub mod mhchem;
pub mod spacing;
pub mod styling;
pub mod styling_layout;

/// Register every definition.
pub fn register_all(r: &mut Registry) {
    accents::register(r);
    enclose::register(r);
    environments::register(r);
    extensible_symbols::register(r);
    functions::register(r);
    mhchem::register(r);
    styling::register(r);
    spacing::register(r);
    kernel_commands::register(r);
    kernel_packages::register(r);
}
