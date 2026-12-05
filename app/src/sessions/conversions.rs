//! The conversion requests: equations of a document into another format, and LaTeX written in its text into
//! equations. Every conversion passes through LaTeX the way the editor does (the equation read as the editor opens
//! it, written as the editor's insert writes it), so a converted equation is the one the user would get by opening
//! it in the editor and inserting it, whatever format it came from. One equation that does not convert is reported
//! and left as it is, with the reason worded for the user (`reasons`); the others are converted.

use super::formulas::{self, equation_latex, mathtype_latex, produce, Wanted};
use super::{language, read_settings, reasons, user_fonts};
use crate::render::FormulaFonts;
use anyhow::{anyhow, Result};
use convert::latex_text;
use protocol::{
    ConvertEquation, ConvertEquations, ConvertTarget, Converted, EquationFormat, EquationNumbering,
    ErrorCode, Formula, FoundLatex, Host, LatexToEquations, NumberEquations, ResponseBody,
};
use settings::TextLanguage;
use tauri::AppHandle;

/// The answer to `convertEquations`.
pub async fn convert_equations(
    app: &AppHandle,
    host: Host,
    request: ConvertEquations,
) -> ResponseBody {
    let (fonts, language) = match read_settings(app) {
        Ok(settings) => (user_fonts(&settings), language(&settings)),
        Err(message) => {
            return ResponseBody::Error {
                code: ErrorCode::SettingsUnreadable,
                message,
            }
        }
    };
    blocking(move || {
        let writing = Writing {
            host,
            target: request.target,
            math_font: &request.math_font,
            fonts,
        };
        let equations = request
            .equations
            .iter()
            .map(|equation| {
                converted(language, || {
                    let (latex, size, display) = source_latex(equation)?;
                    written(&writing, &latex, display, size, equation.number.as_ref())
                })
            })
            .collect();
        ResponseBody::EquationsConverted { equations }
    })
    .await
}

/// The answer to `latexToEquations`: the formulas in each paragraph, in the format the user inserts in.
pub async fn latex_to_equations(
    app: &AppHandle,
    host: Host,
    request: LatexToEquations,
) -> ResponseBody {
    let (format, fonts, language) = match read_settings(app) {
        Ok(settings) => (
            settings.insert_format,
            user_fonts(&settings),
            language(&settings),
        ),
        Err(message) => {
            return ResponseBody::Error {
                code: ErrorCode::SettingsUnreadable,
                message,
            }
        }
    };
    let target = match format {
        EquationFormat::WordEquation => ConvertTarget::WordEquation,
        EquationFormat::MathType => ConvertTarget::MathType,
    };
    blocking(move || {
        let writing = Writing {
            host,
            target,
            math_font: &request.math_font,
            fonts,
        };
        let paragraphs = request
            .paragraphs
            .iter()
            .map(|paragraph| {
                let utf16: Vec<u16> = paragraph.text.encode_utf16().collect();
                latex_text::find(&paragraph.text)
                    .into_iter()
                    .map(|found| FoundLatex {
                        start: found.start as u32,
                        end: found.end as u32,
                        source: String::from_utf16_lossy(&utf16[found.start..found.end]),
                        display: found.display,
                        result: converted(language, || {
                            written(
                                &writing,
                                &found.latex,
                                found.display,
                                paragraph.font_size_pt,
                                None,
                            )
                        }),
                    })
                    .collect()
            })
            .collect();
        ResponseBody::LatexConverted { paragraphs }
    })
    .await
}

/// The answer to `numberEquations`: each Word equation numbered again from its own OMML (or without its number). Its
/// failures are about the OMML read, never the engine's, so they are passed on as they are.
pub async fn number_equations(request: NumberEquations) -> ResponseBody {
    blocking(move || {
        let number = request.number.as_ref().map(formulas::equation_number);
        let equations = request
            .equations
            .iter()
            .map(|equation| {
                failure_as_is(|| {
                    let omml = convert::omml::renumbered(
                        &equation.word_open_xml,
                        number.as_ref(),
                        &request.math_font,
                    )
                    .map_err(|error| anyhow!(error))?;
                    Ok(Converted::Formula {
                        formula: Formula::WordEquation {
                            omml,
                            font_size_pt: equation.font_size_pt,
                        },
                    })
                })
            })
            .collect();
        ResponseBody::EquationsConverted { equations }
    })
    .await
}

/// An equation's LaTeX, as the editor opens it, its size, and whether it is a display equation (a MathType object on
/// a slide by its own data: no paragraph says so).
fn source_latex(equation: &ConvertEquation) -> Result<(String, f64, bool)> {
    match equation.format {
        EquationFormat::WordEquation => equation_latex(&equation.word_open_xml, equation.display)
            .map(|latex| (latex, equation.font_size_pt, equation.display)),
        EquationFormat::MathType => mathtype_latex(
            &equation.word_open_xml,
            equation.math_type_object.as_deref(),
        )
        .map(|(latex, size, display)| {
            let display = if equation.math_type_object.is_some() {
                display
            } else {
                equation.display
            };
            (latex, size, display)
        }),
    }
    .map_err(|error| anyhow!(error))
}

/// What every formula of one request is written as: for which add-in, in which format, with the document's math font
/// and the user's formula fonts.
struct Writing<'a> {
    host: Host,
    target: ConvertTarget,
    math_font: &'a str,
    fonts: FormulaFonts,
}

/// LaTeX as an equation of the target format (or as text), as the editor's insert writes it; a Word equation
/// numbered when `number` says so (text has no number).
fn written(
    writing: &Writing,
    latex: &str,
    display: bool,
    size_pt: f64,
    number: Option<&EquationNumbering>,
) -> Result<Converted> {
    let format = match writing.target {
        ConvertTarget::Latex => {
            return Ok(Converted::Latex {
                text: latex_text::written(latex, display),
            })
        }
        ConvertTarget::WordEquation => EquationFormat::WordEquation,
        ConvertTarget::MathType => EquationFormat::MathType,
    };
    let wanted = Wanted {
        latex,
        display,
        size_pt,
        format,
        math_font: writing.math_font,
        fonts: writing.fonts,
        original: None,
        number,
        host: writing.host,
    };
    Ok(Converted::Formula {
        formula: produce(&wanted)?,
    })
}

fn converted(language: TextLanguage, conversion: impl FnOnce() -> Result<Converted>) -> Converted {
    conversion().unwrap_or_else(|error| Converted::Failed {
        message: reasons::worded(&format!("{error:#}"), language),
    })
}

fn failure_as_is(conversion: impl FnOnce() -> Result<Converted>) -> Converted {
    conversion().unwrap_or_else(|error| Converted::Failed {
        message: format!("{error:#}"),
    })
}

/// Runs a conversion off the async runtime (the engine lays out formulas and draws pictures).
async fn blocking(work: impl FnOnce() -> ResponseBody + Send + 'static) -> ResponseBody {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| ResponseBody::Error {
            code: ErrorCode::ConversionFailed,
            message: format!("the conversion stopped: {error}"),
        })
}
