//! The conversion requests: equations of a document into another format, and LaTeX written in its text into
//! equations. Every conversion passes through LaTeX the way the editor does (the equation read as the editor opens
//! it, written as the editor's insert writes it), so a converted equation is the one the user would get by opening
//! it in the editor and inserting it, whatever format it came from. One equation that does not convert is reported
//! and left as it is; the others are converted.

use super::{equation_latex, equation_omml, mathtype_fonts, mathtype_latex, read_settings};
use anyhow::{anyhow, Result};
use convert::latex_text;
use convert::mathtype::equation;
use protocol::{
    ConvertEquation, ConvertEquations, ConvertTarget, Converted, EquationFormat, ErrorCode,
    FoundLatex, LatexToEquations, ResponseBody,
};
use tauri::AppHandle;

/// The answer to `convertEquations`.
pub async fn convert_equations(app: &AppHandle, request: ConvertEquations) -> ResponseBody {
    let app = app.clone();
    blocking(move || {
        let equations = request
            .equations
            .iter()
            .map(|equation| {
                converted(|| {
                    let (latex, size) = source_latex(equation)?;
                    written(
                        &app,
                        &latex,
                        equation.display,
                        size,
                        request.target,
                        &request.math_font,
                    )
                })
            })
            .collect();
        ResponseBody::EquationsConverted { equations }
    })
    .await
}

/// The answer to `latexToEquations`: the formulas in each paragraph, in the format the user inserts in.
pub async fn latex_to_equations(app: &AppHandle, request: LatexToEquations) -> ResponseBody {
    let format = match read_settings(app) {
        Ok(settings) => settings.insert_format,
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
    let app = app.clone();
    blocking(move || {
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
                        result: converted(|| {
                            written(
                                &app,
                                &found.latex,
                                found.display,
                                paragraph.font_size_pt,
                                target,
                                &request.math_font,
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

/// An equation's LaTeX, as the editor opens it, and its size.
fn source_latex(equation: &ConvertEquation) -> Result<(String, f64)> {
    match equation.format {
        EquationFormat::WordEquation => equation_latex(&equation.word_open_xml, equation.display)
            .map(|latex| (latex, equation.font_size_pt)),
        EquationFormat::MathType => mathtype_latex(&equation.word_open_xml),
    }
    .map_err(|error| anyhow!(error))
}

/// LaTeX as an equation of the target format (or as text), as the editor's insert writes it.
fn written(
    app: &AppHandle,
    latex: &str,
    display: bool,
    size_pt: f64,
    target: ConvertTarget,
    math_font: &str,
) -> Result<Converted> {
    Ok(match target {
        ConvertTarget::Latex => Converted::Latex {
            text: latex_text::written(latex, display),
        },
        ConvertTarget::WordEquation => Converted::WordEquation {
            omml: equation_omml(app, latex, display, math_font)?,
            font_size_pt: size_pt,
        },
        ConvertTarget::MathType => {
            let mathml = crate::render::mathml(app, latex, display)?;
            let fonts = mathtype_fonts().map_err(|error| anyhow!(error.clone()))?;
            let drawn =
                equation::new(&mathml, display, size_pt, fonts).map_err(|error| anyhow!(error))?;
            Converted::MathType {
                object: convert::base64::encode(&drawn.object),
                picture: convert::base64::encode(&drawn.picture),
                width_pt: drawn.width_pt,
                height_pt: drawn.height_pt,
                depth_pt: drawn.depth_pt,
                font_size_pt: size_pt,
            }
        }
    })
}

fn converted(conversion: impl FnOnce() -> Result<Converted>) -> Converted {
    conversion().unwrap_or_else(|error| Converted::Failed {
        message: format!("{error:#}"),
    })
}

/// Runs a conversion off the async runtime (it waits for the render page and draws pictures).
async fn blocking(work: impl FnOnce() -> ResponseBody + Send + 'static) -> ResponseBody {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| ResponseBody::Error {
            code: ErrorCode::ConversionFailed,
            message: format!("the conversion stopped: {error}"),
        })
}
