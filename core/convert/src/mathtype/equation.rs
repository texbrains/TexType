//! A MathType equation as a document holds it: the embedded object with the equation data, and the picture the host
//! shows for it (drawn by `picture`, never by MathType). This is what an add-in inserts.

use super::object;
use super::picture::{self, Fonts, UNITS_PER_INCH};
use super::{mtef, read, sizes, write};

/// An equation ready to insert: the object's bytes, its picture (a placeable WMF) and the picture's size.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub object: Vec<u8>,
    pub picture: Vec<u8>,
    pub width_pt: f64,
    pub height_pt: f64,
    /// how far the picture reaches below the equation's baseline
    pub depth_pt: f64,
}

/// An equation read from a document: its MathML, its full size, and whether it is a display equation (MathType's
/// equation options: not marked inline).
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    pub mathml: String,
    pub size_pt: f64,
    pub display: bool,
}

/// The equation in a MathType object.
pub fn read(object_bytes: &[u8]) -> Result<Read, String> {
    let equation = mtef::from_equation_native(&object::equation_native(object_bytes)?)?;
    Ok(Read {
        mathml: read::to_mathml(&equation),
        size_pt: sizes::full_size_pt(&equation),
        display: equation.equation_options & 0x01 == 0,
    })
}

/// A new equation for MathML, at `size_pt` points.
pub fn new(mathml: &str, display: bool, size_pt: f64, fonts: &Fonts) -> Result<Drawn, String> {
    let mut equation = write::from_mathml(mathml, display)?;
    sizes::set_full_size(&mut equation, size_pt);
    let native = mtef::to_equation_native(&equation);
    drawn(object::new_object(&native), &equation, fonts)
}

/// The object `original` after an edit: the formula's MathML written into its equation (which keeps what the edit
/// does not change), at `size_pt` points.
pub fn edited(
    original: &[u8],
    mathml: &str,
    display: bool,
    size_pt: f64,
    fonts: &Fonts,
) -> Result<Drawn, String> {
    let before = mtef::from_equation_native(&object::equation_native(original)?)?;
    let mut equation = write::edit(&before, mathml, display)?;
    sizes::set_full_size(&mut equation, size_pt);
    let native = mtef::to_equation_native(&equation);
    drawn(
        object::replace_equation_native(original, &native)?,
        &equation,
        fonts,
    )
}

fn drawn(object: Vec<u8>, equation: &mtef::Mtef, fonts: &Fonts) -> Result<Drawn, String> {
    let drawing = picture::draw(equation, fonts)?;
    let points = |units: i32| f64::from(units) * 72.0 / f64::from(UNITS_PER_INCH);
    Ok(Drawn {
        picture: picture::wmf(&drawing, Some(&mtef::write(equation))),
        object,
        width_pt: points(drawing.width),
        height_pt: points(drawing.height),
        depth_pt: points(drawing.height - drawing.baseline),
    })
}
