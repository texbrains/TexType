//! The messages: UTF-8 JSON, one request and one response with the same `id`. Every channel (named pipe,
//! AppleScriptTask with files, loopback HTTP) carries exactly these.

use serde::{Deserialize, Serialize};
use settings::UserSettings;
pub use settings::{EquationFormat, NumberFormat};

/// Version of the app <-> add-in protocol. A peer with another version is refused with a clear message instead of
/// being half understood.
pub const PROTOCOL_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub body: RequestBody,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RequestBody {
    /// The first message of every connection.
    Hello(Hello),
    /// The user's settings (requirement A5: add-ins keep none of their own).
    GetSettings,
    /// Opens the editor for one equation. Answered when the user inserts it (`formulaEdited`) or closes the editor
    /// (`cancelled`); the connection waits meanwhile.
    EditEquation(EditEquation),
    /// Sets the format new Word and WPS Writer equations are inserted in. Answered with the settings.
    SetInsertFormat { format: EquationFormat },
    /// Remembers the equation number format the user chose last: a document without numbers starts with it. Answered
    /// with the settings.
    SetNumberFormat { format: NumberFormat },
    /// Converts equations of a document to another format: answered with `equationsConverted`, one result per
    /// equation, in order.
    ConvertEquations(ConvertEquations),
    /// Turns LaTeX written in a document's text into equations of the format the user inserts in: answered with
    /// `latexConverted`, the formulas found in each paragraph and their equations.
    LatexToEquations(LatexToEquations),
    /// Numbers Word equations again from their own OMML, never through LaTeX: each gets `number`, or loses its number
    /// when it is none. Answered with `equationsConverted`, one result per equation, in order.
    NumberEquations(NumberEquations),
    /// From another copy of the app (host `app`), started while this one runs: shows the main window. Answered with
    /// `shown`. Not an add-in message.
    ShowMainWindow,
    /// The test door, served only by an app started with `--test-door` (the Office runs): an action in the add-ins'
    /// editor window, done through the window's own paths, answered with `editorState` once it is done. Not an add-in
    /// message.
    EditorTest(EditorTest),
}

/// What the test door does in the add-ins' editor window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum EditorTest {
    /// Nothing: the state only.
    State,
    /// Keys typed into the part of the window that has the focus: characters, and named keys in braces (`{End}`,
    /// `{Enter}`, `{Down}`, `{Ctrl+A}`).
    Keys { keys: String },
    /// The formula set to this LaTeX, as if it had been opened with it.
    Set { latex: String },
    /// Text pasted into the formula (the user's clipboard is not used).
    Paste { text: String },
    /// A button pressed: `insert`, `cancel`, or `source` (the LaTeX source shown or hidden).
    Press { button: String },
    /// The focus moved to `formula` or `source`.
    Focus { part: String },
    /// The window drawn into a PNG file at this path.
    Picture { path: String },
}

/// The add-ins' editor window as the test door reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorState {
    /// A formula is open in the window.
    pub open: bool,
    pub visible: bool,
    /// The rows' LaTeX.
    pub latex: String,
    /// The message the window shows (a refused insert), if any.
    pub message: Option<String>,
    /// The LaTeX source's text while it is open.
    pub source: Option<String>,
    /// The completions the source shows, in order.
    pub completions: Vec<String>,
    /// The symbol panel's tabs, and the templates of the tab shown.
    pub tabs: usize,
    pub templates: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberEquations {
    pub equations: Vec<NumberEquation>,
    pub number: Option<EquationNumbering>,
    pub math_font: String,
}

/// One Word equation to number: its export (as in `editEquation`) and its size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberEquation {
    pub word_open_xml: String,
    pub font_size_pt: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertEquations {
    pub equations: Vec<ConvertEquation>,
    pub target: ConvertTarget,
    /// The document's math font: a Word equation names it on every mathematical run.
    pub math_font: String,
}

/// One equation to convert.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertEquation {
    /// The equation as the host exports it (as in `editEquation`; empty for a MathType object on a slide).
    pub word_open_xml: String,
    /// A MathType object on a slide: the object itself (an OLE compound file, base64), as in `editEquation`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub math_type_object: Option<String>,
    pub format: EquationFormat,
    pub display: bool,
    /// The equation's size in points (a MathType equation's own size is read from its data).
    pub font_size_pt: f64,
    /// A numbered equation converted into a Word equation: the number it gets (series and format, read from the
    /// document). None otherwise; a MathType result's number is fields the add-in writes beside it.
    #[serde(default)]
    pub number: Option<EquationNumbering>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConvertTarget {
    WordEquation,
    MathType,
    /// The equation's LaTeX, written as text between delimiters.
    Latex,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexToEquations {
    pub paragraphs: Vec<TextParagraph>,
    pub math_font: String,
}

/// One paragraph's text as the host reads it (its Range.Text), and the size of its text in points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextParagraph {
    pub text: String,
    pub font_size_pt: f64,
}

/// A formula found in a paragraph's text: where it is (UTF-16 units of the text, as the host counts characters), the
/// text there, whether it is a display formula, and its equation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundLatex {
    pub start: u32,
    pub end: u32,
    pub source: String,
    pub display: bool,
    pub result: Converted,
}

/// A formula as the add-in writes it into a document: the same for an inserted, edited or converted one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "camelCase")]
pub enum Formula {
    /// One m:oMath to import; the add-in gives it this size in points. For a presentation host (PowerPoint, WPS
    /// Presentation) it is in PowerPoint's form: its runs carry DrawingML run properties, with that size.
    #[serde(rename_all = "camelCase")]
    WordEquation { omml: String, font_size_pt: f64 },
    /// A MathType object (an OLE compound file) and its picture (a placeable WMF), both base64, and the picture's
    /// size. The add-in shows the picture at that size and lowers it by `depthPt` so the equation's baseline sits on
    /// the text's. `fontSizePt` is the equation's full size, which the object carries itself.
    #[serde(rename_all = "camelCase")]
    MathType {
        object: String,
        picture: String,
        width_pt: f64,
        height_pt: f64,
        depth_pt: f64,
        font_size_pt: f64,
    },
}

/// One equation after a conversion, or why it was not converted (it stays as it is).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Converted {
    Formula {
        formula: Formula,
    },
    /// The text to write in the equation's place.
    Latex {
        text: String,
    },
    Failed {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditEquation {
    /// The equation being edited as the host exports it (its range's WordOpenXML: the m:oMath, or the run holding
    /// the MathType object; in a presentation the m:oMath as the slide stores it), or none for a new equation.
    pub word_open_xml: Option<String>,
    /// A MathType object on a slide being edited: the object itself (an OLE compound file, base64), which a
    /// presentation does not export as a range; none otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub math_type_object: Option<String>,
    /// The edited equation's format; for a new one, none means the format the user inserts in (`insertFormat` in
    /// the settings).
    pub format: Option<EquationFormat>,
    /// A display equation (its own paragraph) rather than inline.
    pub display: bool,
    /// A numbered Word equation: its series and format (the add-in reads them from the document). None for an
    /// unnumbered equation, and for a MathType object, whose number is fields the add-in writes beside it.
    #[serde(default)]
    pub number: Option<EquationNumbering>,
    /// The document's math font: the result names it on every mathematical run.
    pub math_font: String,
    /// The equation's size in points: the edited equation's, or the text's where a new one goes. (A MathType
    /// equation's own size is in its data; the app reads it from there.)
    pub font_size_pt: f64,
}

/// How a Word equation is numbered: the series its number counts in (Word's caption label for equations, 公式 /
/// Equation, or the one the document already uses) and the document's number format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquationNumbering {
    pub label: String,
    pub format: NumberFormat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub protocol: u32,
    pub host: Host,
    pub host_version: String,
    pub addin_version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Host {
    #[serde(rename = "word")]
    Word,
    #[serde(rename = "powerpoint")]
    PowerPoint,
    #[serde(rename = "wps-writer")]
    WpsWriter,
    #[serde(rename = "wps-presentation")]
    WpsPresentation,
    /// Another copy of the app, or the test door's client (not an add-in).
    #[serde(rename = "app")]
    App,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    pub body: ResponseBody,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ResponseBody {
    #[serde(rename_all = "camelCase")]
    Welcome {
        protocol: u32,
        app_version: String,
    },
    Settings {
        settings: UserSettings,
    },
    /// The formula the user inserted in the editor, at the size chosen there.
    FormulaEdited {
        formula: Formula,
    },
    /// The answer to `convertEquations`.
    EquationsConverted {
        equations: Vec<Converted>,
    },
    /// The answer to `latexToEquations`: per paragraph, the formulas found in it.
    LatexConverted {
        paragraphs: Vec<Vec<FoundLatex>>,
    },
    /// The user closed the editor without inserting.
    Cancelled,
    /// The answer to `showMainWindow`.
    Shown,
    /// The answer to `editorTest`.
    EditorState {
        state: EditorState,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    /// The add-in speaks another protocol version than the app.
    ProtocolMismatch,
    /// The request is not a message of this protocol.
    BadRequest,
    /// Another formula is open in the editor; the app brings it to the front.
    Busy,
    /// The equation could not be read into the editor; the message says why.
    UnreadableEquation,
    /// The editor window could not be shown.
    EditorFailed,
    /// The settings file cannot be read (damaged, or written by a newer release).
    SettingsUnreadable,
    /// A conversion could not run at all (one equation that does not convert is reported in the answer instead).
    ConversionFailed,
}

/// The answer to a `hello`: welcome, or a refusal when the versions differ.
pub fn welcome(hello: &Hello, app_version: &str) -> ResponseBody {
    if hello.protocol == PROTOCOL_VERSION {
        ResponseBody::Welcome {
            protocol: PROTOCOL_VERSION,
            app_version: app_version.to_owned(),
        }
    } else {
        ResponseBody::Error {
            code: ErrorCode::ProtocolMismatch,
            message: format!(
                "the add-in speaks protocol {} and the app speaks {PROTOCOL_VERSION}; install the same release of both",
                hello.protocol
            ),
        }
    }
}

/// Reads a request strictly: valid UTF-8 and a known message. The error text is sent back with `bad-request`.
pub fn decode_request(bytes: &[u8]) -> Result<Request, String> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| "the request is not valid UTF-8".to_owned())?;
    serde_json::from_str(text)
        .map_err(|error| format!("the request is not a known message: {error}"))
}

pub fn encode_response(response: &Response) -> Vec<u8> {
    serde_json::to_vec(response).expect("a response always serializes")
}
