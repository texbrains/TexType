//! One add-in request from start to finish: insert, edit, convert, recognise.
//!
//! Owns: the connection to each add-in (named pipe on Windows; AppleScriptTask with files for Word and
//! PowerPoint on macOS; loopback HTTP for WPS on macOS),
//! request routing, cancellation, the list of connected hosts.
//! Limits: messages are defined in core/protocol; this module only carries and routes them.
//!
//! Today: the Windows named pipe, the settings requests, the equation request, the conversions (equations to
//! another format, LaTeX in the text to equations) and Word equations numbered again. A connection starts with
//! `hello`; an `editEquation` opens the editor and is answered when the user cancels or inserts a formula that
//! converts (one that does not stays in the editor, which says why). If the add-in goes away meanwhile (Word closes,
//! the pipe drops), the formula is cancelled and the editor closes. Every formula an answer carries is made in
//! `formulas` (`produce`), whichever request asked for it.

mod conversions;
mod formulas;
#[cfg(windows)]
mod pipe;
mod reasons;

#[cfg(windows)]
pub use conversions::{convert_equations, latex_to_equations, number_equations};
#[cfg(windows)]
pub use pipe::{show_running, start};

use crate::editor_window::{self, EditError, EditorInput};
use crate::render::FormulaFonts;
use anyhow::{anyhow, Result};
use formulas::{equation_latex, mathtype_latex, mathtype_object, produce, Wanted};
use protocol::{
    EditEquation, EquationFormat, ErrorCode, Formula, Host, NumberFormat, ResponseBody,
};
use settings::TextLanguage;
use std::path::PathBuf;

/// The answer to an `editEquation`: the equation the user inserted, `cancelled`, or why the editor could not run.
pub async fn edit_equation(host: Host, mut request: EditEquation) -> ResponseBody {
    let existing = request.word_open_xml.is_some() || request.math_type_object.is_some();
    if existing && request.format.is_none() {
        return error(
            ErrorCode::BadRequest,
            "an existing equation was sent without its format".into(),
        );
    }
    let settings = match read_settings() {
        Ok(settings) => settings,
        Err(message) => return error(ErrorCode::SettingsUnreadable, message),
    };
    let format = request.format.unwrap_or(settings.insert_format);
    let fonts = user_fonts(&settings);
    let language = language(&settings);
    let object = request.math_type_object.as_deref();
    let xml = request.word_open_xml.as_deref().unwrap_or_default();
    let (latex, font_size_pt) = match format {
        _ if !existing => (None, request.font_size_pt),
        EquationFormat::WordEquation => match equation_latex(xml, request.display) {
            Ok(latex) => (Some(latex), request.font_size_pt),
            Err(message) => return error(ErrorCode::UnreadableEquation, message),
        },
        EquationFormat::MathType => match mathtype_latex(xml, object) {
            Ok((latex, size, display)) => {
                // a MathType object on a slide is inline or display by its own data (no paragraph says so)
                if object.is_some() {
                    request.display = display;
                }
                (Some(latex), size)
            }
            Err(message) => return error(ErrorCode::UnreadableEquation, message),
        },
    };
    let input = EditorInput {
        latex,
        font_size_pt,
    };
    // the inserted formula is converted while the editor is open: a formula that does not convert stays there
    let convert = |latex: String, font_size_pt: f64| {
        let request = request.clone();
        async move {
            tokio::task::spawn_blocking(move || {
                inserted(host, &request, format, fonts, &latex, font_size_pt)
            })
            .await
            .map_err(|error| format!("the conversion stopped: {error}"))?
            .map_err(|error| reasons::worded(&format!("{error:#}"), language))
        }
    };
    match editor_window::edit(input, convert).await {
        Ok(None) => ResponseBody::Cancelled,
        Ok(Some(body)) => body,
        Err(EditError::Busy) => error(
            ErrorCode::Busy,
            "another formula is open in the editor".into(),
        ),
        Err(EditError::NoWindow) => self::error(
            ErrorCode::EditorFailed,
            "the editor could not open: the program has no window".into(),
        ),
    }
}

/// The answer for the inserted LaTeX: the formula to write (an edited MathType equation keeps its other records).
fn inserted(
    host: Host,
    request: &EditEquation,
    format: EquationFormat,
    fonts: FormulaFonts,
    latex: &str,
    font_size_pt: f64,
) -> Result<ResponseBody> {
    let existing = request.word_open_xml.is_some() || request.math_type_object.is_some();
    let original = match format {
        EquationFormat::MathType if existing => Some(
            mathtype_object(
                request.word_open_xml.as_deref().unwrap_or_default(),
                request.math_type_object.as_deref(),
            )
            .map_err(|error| anyhow!(error))?,
        ),
        _ => None,
    };
    let formula = produce(&Wanted {
        latex,
        display: request.display,
        size_pt: font_size_pt,
        format,
        math_font: &request.math_font,
        fonts,
        original: original.as_deref(),
        number: request.number.as_ref(),
        host,
    })?;
    Ok(ResponseBody::FormulaEdited { formula })
}

/// The answer to `getSettings`.
pub fn settings() -> ResponseBody {
    settings_answer(read_settings())
}

/// The answer to `setInsertFormat`: the settings with the new format, written to the file.
pub fn set_insert_format(format: EquationFormat) -> ResponseBody {
    change_settings(|settings| settings.insert_format = format)
}

/// The answer to `setNumberFormat`: the settings with the number format the user chose last, written to the file.
pub fn set_number_format(format: NumberFormat) -> ResponseBody {
    change_settings(|settings| settings.number_format = format)
}

fn change_settings(change: impl FnOnce(&mut settings::UserSettings)) -> ResponseBody {
    settings_answer(update_settings(change))
}

/// Reads the settings file, changes it and writes it back; the settings as written.
pub(crate) fn update_settings(
    change: impl FnOnce(&mut settings::UserSettings),
) -> Result<settings::UserSettings, String> {
    let mut settings = read_settings()?;
    change(&mut settings);
    let path = settings_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("the settings folder cannot be created: {error}"))?;
    }
    settings::write(&path, &settings)
        .map_err(|error| format!("the settings file cannot be written: {error}"))?;
    Ok(settings)
}

fn settings_answer(settings: Result<settings::UserSettings, String>) -> ResponseBody {
    match settings {
        Ok(settings) => ResponseBody::Settings { settings },
        Err(message) => error(ErrorCode::SettingsUnreadable, message),
    }
}

/// The fonts the user's style names. A Word equation follows the document and a MathType object holds no style of
/// ours, so no narrower scope reaches the formulas the add-ins write.
fn user_fonts(settings: &settings::UserSettings) -> FormulaFonts {
    FormulaFonts::of(&settings.style.font_profile, &settings.style.cjk_font)
}

/// The language the user's messages are worded in.
pub(crate) fn language(settings: &settings::UserSettings) -> TextLanguage {
    settings.language.resolve(system_is_chinese)
}

/// Whether Windows shows Chinese, as the add-ins' own texts choose (hosts/windows/Shared/Texts.cs).
#[cfg(windows)]
fn system_is_chinese() -> bool {
    // SAFETY: a plain Win32 call without arguments.
    let language = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    // the primary language: LANG_CHINESE, Simplified and Traditional
    language & 0x3ff == 0x04
}

/// The Mac add-ins do not talk to the app yet: Chinese, as the editor's default.
#[cfg(not(windows))]
fn system_is_chinese() -> bool {
    true
}

pub(crate) fn read_settings() -> Result<settings::UserSettings, String> {
    settings::read(&settings_path())
        .map_err(|error| format!("the settings file cannot be read: {error}"))
}

/// The settings file: settings.json in the app's configuration folder, as the system names it (Windows: the roaming
/// application data).
pub fn settings_path() -> PathBuf {
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var_os("APPDATA").expect("Windows sets APPDATA"));
    #[cfg(not(windows))]
    let base = PathBuf::from(std::env::var_os("HOME").expect("the system sets HOME"))
        .join("Library/Application Support");
    base.join(protocol::product::IDENTIFIER)
        .join("settings.json")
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
    let (format, size) = match mathtype {
        Some((size, _)) => (EquationFormat::MathType, size),
        None => (EquationFormat::WordEquation, 12.0),
    };
    let wanted = Wanted {
        latex: &latex,
        display,
        size_pt: size,
        format,
        math_font: &math_font,
        fonts: FormulaFonts::default(),
        original: None,
        number: None,
        host: Host::Word,
    };
    match produce(&wanted)? {
        Formula::WordEquation { omml, .. } => println!("{omml}"),
        Formula::MathType {
            object,
            picture,
            width_pt,
            height_pt,
            depth_pt,
            ..
        } => {
            let stem = mathtype
                .as_ref()
                .map(|(_, stem)| stem)
                .ok_or_else(|| anyhow!(USAGE))?;
            let object = convert::base64::decode(&object).map_err(|error| anyhow!(error))?;
            let picture = convert::base64::decode(&picture).map_err(|error| anyhow!(error))?;
            std::fs::write(stem.with_extension("bin"), &object)?;
            std::fs::write(stem.with_extension("wmf"), &picture)?;
            println!(
                "object {} bytes, picture {} bytes, {width_pt} x {height_pt} pt, depth {depth_pt} pt",
                object.len(),
                picture.len(),
            );
        }
    }
    Ok(true)
}
