//! The editing core (ui/kernel/EDITING.md): the formula being edited and everything about where the caret can be,
//! how it moves, what is selected and where a click lands. Ported from the TypeScript editing core (ui/kernel/src) and
//! the parts of the editing model it drives (offsets and selection, ui/kernel/src/kernel/editor-model); the windows
//! send it events and draw what it returns (core/typeset's view and geometry). No window code.
//!
//! - `editor`: the formula being edited and the keys it takes; `typing` (characters, symbol sequences, inserting
//!   LaTeX), `latex_box` (a command typed with its candidates), `source_wrapper` (\mathbf, \bar typed around their
//!   argument), `fences`, `delete` and `delete_range`, `arrays` (rows, columns, Enter and &), `styling` (the typed
//!   style and the style buttons), `judge` with `judgment` (upright names and units, quick escapes), `mouse`;
//! - `rows`: the formula rows of the editor window (one editor per row, the selection across rows, one history),
//!   where they stand, the mouse on them, dragging a selection, the clipboard, the LaTeX source applied to them;
//! - `source`: LaTeX source as text (a row's stored LaTeX, rows written for the user, the source view's text read
//!   back, a draft's completeness and preview, the completions of a command typed in it);
//! - `drop`: a dragged selection let go in a formula;
//! - `history`: undo and redo;
//! - `completion`: the candidates of a command being typed;
//! - `content`: the atoms of a range, their LaTeX, removing them;
//! - `model`: the atoms in offset order, the selection, the caret's level, the last layout's geometry;
//! - `structures`: the slots of every structure in keyboard order (the one table);
//! - `stops`: where the caret may stand;
//! - `navigation`: Left/Right, Home/End, Tab, Up/Down;
//! - `selection`: runs of siblings, extension, items and slots;
//! - `pointer`: the stop or item a point means;
//! - `shapes`: the caret, the empty-slot markers and the selection's boxes to draw;
//! - `text`: text and math at text runs;
//! - `restore`: the caret carried through a rewrite.

pub mod arrays;
pub mod command_insert;
pub mod completion;
pub mod content;
mod delete;
mod delete_range;
mod drop;
pub mod editor;
mod fences;
pub mod history;
mod judge;
pub mod judgment;
mod latex_box;
pub mod model;
mod mouse;
pub mod navigation;
pub mod pointer;
pub mod restore;
pub mod rows;
pub mod selection;
pub mod shapes;
pub mod source;
mod source_wrapper;
pub mod stops;
pub mod structures;
pub mod styling;
pub mod text;
mod typing;

pub use model::Model;
