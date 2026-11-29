//! MathType equations: MathType's equation data (MTEF v5 in the Equation Native stream) as MathType 6 and 7 store
//! it. TexType's own codec, designed from the format; MathType itself is the judge (testing/corpus/mathtype,
//! core/convert/tests/mathtype.rs):
//! - `mtef`: the records, kept whole (every stored equation reads and writes back byte for byte);
//! - `read`: an equation as MathML, compared with MathType's own MathML export and with the MathML its import was
//!   given;
//! - `write`: MathML as an equation, compared with MathType's own records for the same formulas (`characters`:
//!   which style or font draws each character);
//! - `picture`: the picture Word shows for an equation, drawn as MathType draws it, compared with MathType's own
//!   pictures;
//! - `sizes`: the equation's type sizes (its full size is the size it is inserted at);
//! - `object`: the embedded object (an OLE compound file) that holds the equation data in a document, and `word`:
//!   that object in Word's export of a range;
//! - `equation`: the object and its picture together, as an add-in inserts them.

mod characters;
pub mod equation;
mod mathml;
pub mod mtef;
pub mod object;
pub mod picture;
pub mod read;
pub(crate) mod records;
pub mod sizes;
pub mod word;
pub mod write;
