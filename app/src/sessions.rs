//! One add-in request from start to finish: insert, edit, convert, recognise.
//!
//! Owns: the connection to each add-in (named pipe on Windows; AppleScriptTask with files for Word and
//! PowerPoint on macOS; loopback HTTP for WPS on macOS),
//! request routing, cancellation, the list of connected hosts.
//! Limits: messages are defined in core/protocol; this module only carries and routes them.
//!
//! Today: the Windows named pipe, the settings requests and the Word equation request. A connection starts with
//! `hello`; an `editEquation` opens the editor and is answered when the user cancels or inserts a formula that
//! converts (one that does not stays in the editor, which says why). If the add-in goes away meanwhile (Word closes,
//! the pipe drops), the formula is cancelled and the editor closes. A Word equation is answered as OMML, a MathType
//! equation as the object and picture to insert.

mod conversions;
#[cfg(windows)]
mod pipe;

pub use conversions::{convert_equations, latex_to_equations};

#[cfg(windows)]
pub use pipe::start;

use crate::editor_window::{self, EditError, EditorInput};
use anyhow::{anyhow, Result};
use convert::mathtype::equation::{self, Drawn};
use convert::mathtype::picture::Fonts;
use protocol::{EditEquation, EquationFormat, ErrorCode, ResponseBody};
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::{AppHandle, Manager};

/// The answer to an `editEquation`: the equation the user inserted, `cancelled`, or why the editor could not run.
pub async fn edit_equation(app: &AppHandle, request: EditEquation) -> ResponseBody {
    let format = match request.format {
        Some(format) => format,
        None => match read_settings(app) {
            Ok(settings) => settings.insert_format,
            Err(message) => return error(ErrorCode::SettingsUnreadable, message),
        },
    };
    let (latex, font_size_pt) = match (&request.word_open_xml, format) {
        (None, _) => (None, request.font_size_pt),
        (Some(xml), EquationFormat::WordEquation) => match equation_latex(xml, request.display) {
            Ok(latex) => (Some(latex), request.font_size_pt),
            Err(message) => return error(ErrorCode::UnreadableEquation, message),
        },
        (Some(xml), EquationFormat::MathType) => match mathtype_latex(xml) {
            Ok((latex, size)) => (Some(latex), size),
            Err(message) => return error(ErrorCode::UnreadableEquation, message),
        },
    };
    let input = EditorInput {
        latex,
        display: request.display,
        font_size_pt,
    };
    // the inserted formula is converted while the editor is open: a formula that does not convert stays there
    let convert = |latex: String, font_size_pt: f64| {
        let (app, request) = (app.clone(), request.clone());
        async move {
            tauri::async_runtime::spawn_blocking(move || {
                inserted(&app, &request, format, &latex, font_size_pt)
            })
            .await
            .map_err(|error| format!("the conversion stopped: {error}"))?
            .map_err(|error| format!("{error:#}"))
        }
    };
    match editor_window::edit(app, input, convert).await {
        Ok(None) => ResponseBody::Cancelled,
        Ok(Some(body)) => body,
        Err(EditError::Busy) => error(
            ErrorCode::Busy,
            "another formula is open in the editor".into(),
        ),
        Err(EditError::Window(error)) => self::error(
            ErrorCode::EditorFailed,
            format!("the editor could not open: {error}"),
        ),
    }
}

/// The answer for the inserted LaTeX: the Word equation or the MathType object to write.
fn inserted(
    app: &AppHandle,
    request: &EditEquation,
    format: EquationFormat,
    latex: &str,
    font_size_pt: f64,
) -> Result<ResponseBody> {
    match format {
        EquationFormat::WordEquation => Ok(ResponseBody::EquationEdited {
            omml: equation_omml(app, latex, request.display, &request.math_font)?,
            font_size_pt,
        }),
        EquationFormat::MathType => {
            let mathml = crate::render::mathml(app, latex, request.display)?;
            let fonts = mathtype_fonts().map_err(|error| anyhow!(error.clone()))?;
            let drawn = match &request.word_open_xml {
                None => equation::new(&mathml, request.display, font_size_pt, fonts),
                Some(xml) => mathtype_object(xml).and_then(|original| {
                    equation::edited(&original, &mathml, request.display, font_size_pt, fonts)
                }),
            }
            .map_err(|error| anyhow!(error))?;
            Ok(mathtype_edited(drawn, font_size_pt))
        }
    }
}

fn mathtype_edited(drawn: Drawn, font_size_pt: f64) -> ResponseBody {
    ResponseBody::MathTypeEdited {
        object: convert::base64::encode(&drawn.object),
        picture: convert::base64::encode(&drawn.picture),
        width_pt: drawn.width_pt,
        height_pt: drawn.height_pt,
        depth_pt: drawn.depth_pt,
        font_size_pt,
    }
}

/// A Word equation (its range's WordOpenXML) as the LaTeX the editor opens.
fn equation_latex(word_open_xml: &str, display: bool) -> Result<String, String> {
    let mathml = convert::omml::omml_to_mathml(word_open_xml, display)?;
    convert::omml::word_equation_latex(&mathml)
}

/// The MathType object in a range's export.
fn mathtype_object(word_open_xml: &str) -> Result<Vec<u8>, String> {
    let object = convert::mathtype::word::exported_object(word_open_xml)?;
    if !convert::mathtype::word::is_mathtype(&object.prog_id) {
        return Err(format!(
            "the object is a {}, not a MathType equation",
            object.prog_id
        ));
    }
    Ok(object.bytes)
}

/// A MathType equation (the export of the run holding it) as the LaTeX the editor opens, and its size.
fn mathtype_latex(word_open_xml: &str) -> Result<(String, f64), String> {
    let read = equation::read(&mathtype_object(word_open_xml)?)?;
    Ok((
        convert::omml::word_equation_latex(&read.mathml)?,
        read.size_pt,
    ))
}

/// MathType's fonts, measured from the bundled files (loaded once).
fn mathtype_fonts() -> Result<&'static Fonts, &'static String> {
    static FONTS: OnceLock<Result<Fonts, String>> = OnceLock::new();
    FONTS
        .get_or_init(|| Fonts::with_mathtype_fonts(&fonts_dir()))
        .as_ref()
}

/// The bundled fonts: `resources/fonts` beside the installed program; in a development build, the repository's.
fn fonts_dir() -> PathBuf {
    let installed = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("resources").join("fonts")));
    match installed {
        Some(dir) if dir.join("index.txt").is_file() => dir,
        _ => PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../resources/fonts")),
    }
}

/// The edited LaTeX as the m:oMath to import, naming the document's math font. Waits for the render page.
fn equation_omml(app: &AppHandle, latex: &str, display: bool, math_font: &str) -> Result<String> {
    let mathml = crate::render::mathml(app, latex, display)?;
    let omml = convert::omml::mathml_to_omml(&mathml).map_err(|error| anyhow!(error))?;
    convert::omml::insertion_omml(&omml, math_font).map_err(|error| anyhow!(error))
}

/// The answer to `getSettings`.
pub fn settings(app: &AppHandle) -> ResponseBody {
    settings_answer(read_settings(app))
}

/// The answer to `setInsertFormat`: the settings with the new format, written to the file.
pub fn set_insert_format(app: &AppHandle, format: EquationFormat) -> ResponseBody {
    settings_answer(read_settings(app).and_then(|mut settings| {
        settings.insert_format = format;
        let path = settings_path(app)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|error| format!("the settings folder cannot be created: {error}"))?;
        }
        settings::write(&path, &settings)
            .map_err(|error| format!("the settings file cannot be written: {error}"))?;
        Ok(settings)
    }))
}

fn settings_answer(settings: Result<settings::UserSettings, String>) -> ResponseBody {
    match settings {
        Ok(settings) => ResponseBody::Settings { settings },
        Err(message) => error(ErrorCode::SettingsUnreadable, message),
    }
}

fn read_settings(app: &AppHandle) -> Result<settings::UserSettings, String> {
    settings::read(&settings_path(app)?)
        .map_err(|error| format!("the settings file cannot be read: {error}"))
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("settings.json"))
        .map_err(|error| format!("the settings folder is unknown: {error}"))
}

fn error(code: ErrorCode, message: String) -> ResponseBody {
    ResponseBody::Error { code, message }
}

const USAGE: &str =
    "usage: app equation <latex> [--display] [--math-font <name>] [--mathtype <size> <file stem>]";

/// `app equation <latex> [--display] [--math-font <name>] [--mathtype <size> <file stem>]`: prints the Word
/// equation (m:oMath) an add-in would insert for the LaTeX, made the same way; with `--mathtype`, writes the
/// MathType object and picture an add-in would insert at that size (`<stem>.bin`, `<stem>.wmf`) and prints their
/// size.
pub fn command(args: &[String]) -> Result<bool> {
    if args.first().map(String::as_str) != Some("equation") {
        return Ok(false);
    }
    let latex = args.get(1).ok_or_else(|| anyhow!(USAGE))?.clone();
    let (mut display, mut math_font, mut mathtype) = (false, "Cambria Math".to_owned(), None);
    let mut options = args[2..].iter();
    while let Some(option) = options.next() {
        match option.as_str() {
            "--display" => display = true,
            "--math-font" => math_font = options.next().ok_or_else(|| anyhow!(USAGE))?.clone(),
            "--mathtype" => {
                let size = options.next().ok_or_else(|| anyhow!(USAGE))?;
                let size = size.parse::<f64>().map_err(|_| anyhow!(USAGE))?;
                let stem = options.next().ok_or_else(|| anyhow!(USAGE))?;
                mathtype = Some((size, PathBuf::from(stem)));
            }
            unknown => return Err(anyhow!("unknown option {unknown}\n{USAGE}")),
        }
    }
    crate::shell::run_task(move |app| {
        let Some((size, stem)) = mathtype else {
            println!("{}", equation_omml(app, &latex, display, &math_font)?);
            return Ok(());
        };
        let mathml = crate::render::mathml(app, &latex, display)?;
        let fonts = mathtype_fonts().map_err(|error| anyhow!(error.clone()))?;
        let drawn = equation::new(&mathml, display, size, fonts).map_err(|error| anyhow!(error))?;
        std::fs::write(stem.with_extension("bin"), &drawn.object)?;
        std::fs::write(stem.with_extension("wmf"), &drawn.picture)?;
        println!(
            "object {} bytes, picture {} bytes, {} x {} pt, depth {} pt",
            drawn.object.len(),
            drawn.picture.len(),
            drawn.width_pt,
            drawn.height_pt,
            drawn.depth_pt
        );
        Ok(())
    })?;
    Ok(true)
}
