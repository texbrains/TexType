//! Formulas in and out of a document, the one place for both: an equation an add-in exported read as the LaTeX the
//! editor opens, and LaTeX made into the formula an add-in writes (`produce`). The editor's insert, the conversions,
//! LaTeX in a document's text and the `app equation` command all make their formulas here, so the same LaTeX gives
//! the same formula whichever command wrote it.

use crate::render::FormulaFonts;
use anyhow::{anyhow, Result};
use convert::mathtype::equation;
use convert::mathtype::picture::Fonts;
use convert::omml::{self, EquationNumber};
use protocol::{
    Counter, CounterStyle, EquationFormat, EquationNumbering, Formula, Host, NumberPart,
};
use std::path::PathBuf;
use std::sync::OnceLock;

/// What to make: the LaTeX, inline or display, the size in points, the format, the document's math font (named on
/// every run of a Word equation), the formula fonts it is read with (the user's style), for an edited MathType
/// equation the object it replaces (its records the edit does not change are kept), and for a numbered Word equation
/// its number (a MathType object's number is fields the add-in writes beside it).
pub(super) struct Wanted<'a> {
    pub latex: &'a str,
    pub display: bool,
    pub size_pt: f64,
    pub format: EquationFormat,
    pub math_font: &'a str,
    pub fonts: FormulaFonts,
    pub original: Option<&'a [u8]>,
    pub number: Option<&'a EquationNumbering>,
    /// The add-in it is for: a slide's equation is written in PowerPoint's form.
    pub host: Host,
}

/// The formula an add-in writes for `wanted`.
pub(super) fn produce(wanted: &Wanted) -> Result<Formula> {
    let slide = matches!(wanted.host, Host::PowerPoint | Host::WpsPresentation);
    // a MathType object on a slide is a shape of its own, never in a line of text: a new one is a display equation
    // (an edited one keeps its own form)
    let display = wanted.display
        || (slide && wanted.format == EquationFormat::MathType && wanted.original.is_none());
    let mathml = crate::render::mathml(wanted.latex, display, wanted.fonts)?;
    match wanted.format {
        EquationFormat::WordEquation => {
            let omml = convert::omml::mathml_to_omml(&mathml).map_err(|error| anyhow!(error))?;
            let mut omml = convert::omml::insertion_omml(&omml, wanted.math_font)
                .map_err(|error| anyhow!(error))?;
            // the number after the document's math font: it takes the formula's font
            if let Some(numbering) = wanted.number {
                omml = convert::omml::numbered_equation(&omml, &equation_number(numbering))
                    .map_err(|error| anyhow!(error))?;
            }
            if slide {
                omml = convert::omml::presentation_omml(&omml, wanted.size_pt)
                    .map_err(|error| anyhow!(error))?;
            }
            Ok(Formula::WordEquation {
                omml,
                font_size_pt: wanted.size_pt,
            })
        }
        EquationFormat::MathType => {
            let fonts = mathtype_fonts().map_err(|error| anyhow!(error.clone()))?;
            let drawn = match wanted.original {
                None => equation::new(&mathml, display, wanted.size_pt, fonts),
                Some(original) => {
                    equation::edited(original, &mathml, display, wanted.size_pt, fonts)
                }
            }
            .map_err(|error| anyhow!(error))?;
            Ok(Formula::MathType {
                object: convert::base64::encode(&drawn.object),
                picture: convert::base64::encode(&drawn.picture),
                width_pt: drawn.width_pt,
                height_pt: drawn.height_pt,
                depth_pt: drawn.depth_pt,
                font_size_pt: wanted.size_pt,
            })
        }
    }
}

/// The number an add-in asked for, as the converter writes it.
pub(super) fn equation_number(numbering: &EquationNumbering) -> EquationNumber<'_> {
    EquationNumber {
        label: &numbering.label,
        parts: numbering.parts.iter().map(number_part).collect(),
    }
}

fn number_part(part: &NumberPart) -> omml::NumberPart<'_> {
    match part {
        NumberPart::Text { text } => omml::NumberPart::Text(text),
        NumberPart::Counter { counter, style } => omml::NumberPart::Counter(
            match counter {
                Counter::Chapter => omml::Counter::Chapter,
                Counter::Section => omml::Counter::Section,
                Counter::Equation => omml::Counter::Equation,
            },
            match style {
                CounterStyle::Arabic => omml::CounterStyle::Arabic,
                CounterStyle::UpperRoman => omml::CounterStyle::UpperRoman,
                CounterStyle::LowerRoman => omml::CounterStyle::LowerRoman,
                CounterStyle::UpperLetter => omml::CounterStyle::UpperLetter,
                CounterStyle::LowerLetter => omml::CounterStyle::LowerLetter,
            },
        ),
    }
}

/// A Word equation (its range's WordOpenXML) as the LaTeX the editor opens.
pub(super) fn equation_latex(word_open_xml: &str, display: bool) -> Result<String, String> {
    let mathml = convert::omml::omml_to_mathml(word_open_xml, display)?;
    convert::omml::word_equation_latex(&mathml)
}

/// The MathType object an add-in sent: on a slide the object itself (base64), in a document the export of the run
/// holding it.
pub(super) fn mathtype_object(
    word_open_xml: &str,
    object: Option<&str>,
) -> Result<Vec<u8>, String> {
    if let Some(object) = object {
        return convert::base64::decode(object);
    }
    let object = convert::mathtype::word::exported_object(word_open_xml)?;
    if !convert::mathtype::word::is_mathtype(&object.prog_id) {
        return Err(format!(
            "the object is a {}, not a MathType equation",
            object.prog_id
        ));
    }
    Ok(object.bytes)
}

/// A MathType equation (as `mathtype_object` takes it) as the LaTeX the editor opens, its size, and whether it is a
/// display equation by its own data.
pub(super) fn mathtype_latex(
    word_open_xml: &str,
    object: Option<&str>,
) -> Result<(String, f64, bool), String> {
    let read = equation::read(&mathtype_object(word_open_xml, object)?)?;
    Ok((
        convert::omml::word_equation_latex(&read.mathml)?,
        read.size_pt,
        read.display,
    ))
}

/// MathType's fonts, measured from the bundled files (loaded once).
fn mathtype_fonts() -> Result<&'static Fonts, &'static String> {
    static FONTS: OnceLock<Result<Fonts, String>> = OnceLock::new();
    FONTS
        .get_or_init(|| fonts_dir().and_then(|dir| Fonts::with_mathtype_fonts(&dir)))
        .as_ref()
}

/// The bundled fonts: `resources/fonts` beside the program; a development build without them there uses the
/// repository's (a release build never names the build machine's folders).
fn fonts_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe()
        .map_err(|error| format!("the program's folder is unknown: {error}"))?;
    let installed = exe
        .parent()
        .ok_or("the program has no folder")?
        .join("resources")
        .join("fonts");
    #[cfg(debug_assertions)]
    if !installed.join("index.txt").is_file() {
        return Ok(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../resources/fonts"
        )));
    }
    Ok(installed)
}
