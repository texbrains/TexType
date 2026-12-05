//! The atom classes: their constructors, their JSON (toJson) and their LaTeX (_serialize). Ported from
//! ui/kernel/src/kernel/atoms/.

pub mod array;
pub mod array_edit;
pub mod macro_atom;
pub mod placeholder;
pub mod simple;
pub mod structures;

pub use array::{new_array, new_table_mark, ArrayData, ArrayOptions, CellWrapper};
pub use macro_atom::{new_macro, new_macro_argument, MacroOptions};
pub use placeholder::{new_placeholder, new_prompt};
pub use simple::{
    new_accent, new_composition, new_error, new_group, new_latex, new_latex_group, new_overlap,
    new_phantom, new_spacing, new_subsup, new_surd, new_text, new_tooltip, CreateOptions,
    PhantomFlags,
};
pub use structures::{
    new_box, new_chem, new_enclose, new_extensible_symbol, new_genfrac, new_leftright,
    new_middle_delim, new_operator, new_overunder, new_sized_delim, GenfracOptions,
    OverunderOptions,
};
