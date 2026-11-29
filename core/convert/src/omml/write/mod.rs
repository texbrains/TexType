//! MathML -> OMML:
//! - `prep`: the MathML passes before the projection (ValidateMathMlForOmml ...
//!   ReplaceExtendedIntegralsWithOfficePlaceholders);
//! - `proj`: MathMlOmmlProjection.Project, the OMML passes after it
//!   (ExtractSingleOMath ... NormalizeGeneratedOmmlArgumentOrder) and
//!   TexType's numbered equation in Word's native #(SEQ) form (`proj::numbered`).

pub(super) mod prep;
pub(super) mod proj;
