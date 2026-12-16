//! One add-in request from start to finish: the panel, writing a formula, converting, recognising.
//!
//! Owns: the connection to each add-in (named pipe on Windows; AppleScriptTask with files for Word and
//! PowerPoint on macOS; loopback HTTP for WPS on macOS),
//! request routing, cancellation, the list of connected hosts.
//! Limits: messages are defined in core/protocol; this module only carries and routes them.
//!
//! Today: the Windows named pipe, the settings requests, the panel (`panel` shows it for what the caret is at,
//! `panelWait` waits for the user's action there, `writeFormula` makes the formula an insert writes), the conversions
//! (equations to another format, LaTeX in the text to equations) and Word equations numbered again. A connection
//! starts with `hello`. If the add-in goes away while it waits (its host closes, the pipe drops), the panel hides when
//! it worked for it. Every formula an answer carries is made in `formulas` (`produce`), whichever request asked for it.

// the add-ins' requests, which arrive on the Windows pipe only
#[cfg(windows)]
mod conversions;
mod formulas;
#[cfg(windows)]
mod pipe;
mod reasons;

#[cfg(windows)]
pub use conversions::{convert_equations, latex_to_equations, number_equations};
#[cfg(windows)]
pub use pipe::{show_running, start};

use crate::panel::{self, PanelContent, PanelView};
use crate::render::FormulaFonts;
use anyhow::{anyhow, Result};
use formulas::{equation_latex, mathtype_latex, mathtype_object, produce, Wanted};
use protocol::{
    EditEquation, EquationFormat, ErrorCode, Formula, Host, NumberFormat, Panel, PanelPlace,
    ResponseBody, WriteFormula,
};
use settings::TextLanguage;
use std::path::PathBuf;

/// The answer to a `panel` from an add-in in host `process`: the panel shown for its window, with the equation the
/// caret is on read into LaTeX (one that cannot be read shows why).
pub fn show_panel(process: u32, host: Host, request: Panel) -> ResponseBody {
    if !panel::has_windows() {
        return error(
            ErrorCode::EditorFailed,
            "the panel could not open: the program has no window".into(),
        );
    }
    let content = match request.place {
        PanelPlace::New { mark } => PanelContent::New { mark },
        PanelPlace::Equation { equation } => match equation_text(&equation) {
            Ok(latex) => PanelContent::Equation { latex },
            Err(message) => {
                // an unreadable settings file: the system's language
                let language = read_settings().map_or_else(
                    |_| {
                        if system_is_chinese() {
                            TextLanguage::Zh
                        } else {
                            TextLanguage::En
                        }
                    },
                    |settings| language(&settings),
                );
                PanelContent::Unreadable {
                    message: reasons::worded(&message, language),
                }
            }
        },
    };
    panel::show(
        process,
        &PanelView {
            window: request.window,
            caret: request.caret,
            content,
            focus: request.focus,
            numbering: matches!(host, Host::Word | Host::WpsWriter),
        },
    );
    ResponseBody::Shown
}

/// The LaTeX of an equation in a document or on a slide, in its format.
fn equation_text(equation: &EditEquation) -> Result<String, String> {
    let xml = equation.word_open_xml.as_deref().unwrap_or_default();
    match equation.format {
        Some(EquationFormat::WordEquation) => equation_latex(xml, equation.display),
        Some(EquationFormat::MathType) => {
            mathtype_latex(xml, equation.math_type_object.as_deref()).map(|(latex, ..)| latex)
        }
        None => Err("an equation was sent without its format".into()),
    }
}

/// The answer to a `writeFormula`: the formula for the LaTeX at the place described (an edited MathType equation keeps
/// its other records), or why it cannot be made, worded for the user.
pub async fn write_formula(host: Host, request: WriteFormula) -> ResponseBody {
    let settings = match read_settings() {
        Ok(settings) => settings,
        Err(message) => return error(ErrorCode::SettingsUnreadable, message),
    };
    let language = language(&settings);
    let fonts = user_fonts(&settings);
    let format = request.equation.format.unwrap_or(settings.insert_format);
    let made = tokio::task::spawn_blocking(move || written(host, request, format, fonts)).await;
    match made {
        Ok(Ok(formula)) => ResponseBody::FormulaEdited { formula },
        Ok(Err(failure)) => error(
            ErrorCode::ConversionFailed,
            reasons::worded(&format!("{failure:#}"), language),
        ),
        Err(stopped) => error(
            ErrorCode::ConversionFailed,
            format!("the conversion stopped: {stopped}"),
        ),
    }
}

fn written(
    host: Host,
    request: WriteFormula,
    format: EquationFormat,
    fonts: FormulaFonts,
) -> Result<Formula> {
    let equation = &request.equation;
    let existing = equation.word_open_xml.is_some() || equation.math_type_object.is_some();
    let xml = equation.word_open_xml.as_deref().unwrap_or_default();
    let object = equation.math_type_object.as_deref();
    let mut display = equation.display;
    let original = match format {
        EquationFormat::MathType if existing => {
            // a MathType object on a slide is inline or display by its own data (no paragraph says so)
            if object.is_some() {
                display = mathtype_latex(xml, object)
                    .map_err(|error| anyhow!(error))?
                    .2;
            }
            Some(mathtype_object(xml, object).map_err(|error| anyhow!(error))?)
        }
        _ => None,
    };
    produce(&Wanted {
        latex: &request.latex,
        display,
        size_pt: equation_size(equation, xml, object, format, existing)?,
        format,
        math_font: &equation.math_font,
        fonts,
        original: original.as_deref(),
        number: equation.number.as_ref(),
        host,
    })
}

/// The size a written formula gets: an edited MathType equation keeps its own (in its data), else the size sent.
fn equation_size(
    equation: &EditEquation,
    xml: &str,
    object: Option<&str>,
    format: EquationFormat,
    existing: bool,
) -> Result<f64> {
    if existing && format == EquationFormat::MathType {
        return Ok(mathtype_latex(xml, object)
            .map_err(|error| anyhow!(error))?
            .1);
    }
    Ok(equation.font_size_pt)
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
