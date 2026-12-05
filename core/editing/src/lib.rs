//! The editing core (ui/kernel/EDITING.md): the formula being edited and everything about where the caret can be,
//! how it moves, what is selected and where a click lands. Ported from the TypeScript editing core (ui/kernel/src) and
//! the parts of the editing model it drives (offsets and selection, ui/kernel/src/kernel/editor-model); the windows
//! send it events and draw what it returns (core/typeset's view and geometry). No window code.
//!
//! - `model`: the atoms in offset order, the selection, the caret's level, the last layout's geometry;
//! - `structures`: the slots of every structure in keyboard order (the one table);
//! - `stops`: where the caret may stand;
//! - `navigation`: Left/Right, Home/End, Tab, Up/Down;
//! - `selection`: runs of siblings, extension, items and slots;
//! - `pointer`: the stop or item a point means;
//! - `shapes`: the caret, the empty-slot markers and the selection's boxes to draw;
//! - `text`: text and math at text runs;
//! - `restore`: the caret carried through a rewrite.

pub mod model;
pub mod navigation;
pub mod pointer;
pub mod restore;
pub mod selection;
pub mod shapes;
pub mod stops;
pub mod structures;
pub mod text;

pub use model::Model;
