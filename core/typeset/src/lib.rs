//! The formula engine: LaTeX laid out by TeX's own algorithm, and drawn.
//!
//! - TeX's arithmetic, fonts, nodes, noads, packaging, math typesetting and shipout, ported literally from tex.web
//!   (arith, tfm, nodes, noads, pack, math_subroutines, mlist, shipout);
//! - LaTeX's math setup: families, parameters, the font cache (latex); spacing adjustments (spacing);
//! - math lists in the JSON form of TeX's \showlists (mlist_json), for LaTeX templates and the comparison with LaTeX;
//! - the command table, one entry per command (commands; so far the symbols and environments);
//! - the formula's atoms -> noads with LaTeX's semantics (layout), and the whole picture path LaTeX -> SVG
//!   (render::render_engine_svg), with the engine's data built in (render::data);
//! - the formula as a list of things to draw (view), which the pictures and the windows draw, and the editor's
//!   geometry of a formula (geometry: caret stops, empty-slot markers, regions);
//! - the same atoms as MathML for Word and MathType equations (mathml::latex_to_mathml).
//!
//! In and out: a math list -> boxes -> placed glyphs and rules.
//!
//! Where the first version of this code comes from: docs/SOURCES.md (ported from ui/kernel/src/layout).

pub mod arith;
pub mod commands;
pub mod fonts;
pub mod geometry;
pub mod latex;
pub mod layout;
pub mod math_subroutines;
pub mod mathml;
pub mod mhchem;
pub mod mlist;
pub mod mlist_json;
pub mod noads;
pub mod nodes;
pub mod operand;
pub mod pack;
pub mod parse;
pub mod render;
pub mod shipout;
pub mod spacing;
pub mod svg;
pub mod tfm;
pub mod view;

pub use math_subroutines::{MathEnv, Typesetter};
