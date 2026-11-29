//! Word OMML -> MathML: OmmlMathMlProjection.Project and
//! WordOmmlConverter.TransformOmmlToMathMl from the Windows add-in.

mod contracts;
mod projection;
mod transform;
mod xml;

pub(super) fn omml_to_mathml(omml: &str, display: bool) -> Result<String, String> {
    transform::omml_to_mathml(omml, display)
}

/// The one m:oMath of an export without the equation number numbered_omml or numbered_equation wrote around it.
pub(super) fn without_number(
    word_open_xml: &str,
) -> Result<
    (
        crate::omml::dotnet::dom::Doc,
        crate::omml::dotnet::dom::NodeId,
    ),
    String,
> {
    transform::strip_native_equation_number(word_open_xml)
}
