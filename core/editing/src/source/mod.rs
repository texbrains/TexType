//! LaTeX source as text (ui/editor/src/clipboard, source-editor): scanning it, a row's LaTeX as the rows store it,
//! rows written for the user (a copy as text, the source view) and the source view's text read back, and the user's spellings at the app's edges.

pub mod complete;
pub mod draft;
pub mod format;
pub mod normalize;
pub mod parse;
pub mod scan;
