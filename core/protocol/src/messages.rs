//! The messages: UTF-8 JSON, one request and one response with the same `id`. Every channel (named pipe,
//! AppleScriptTask with files, loopback HTTP) carries exactly these.

use serde::{Deserialize, Serialize};
pub use settings::EquationFormat;
use settings::UserSettings;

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
    /// Opens the editor for one Word equation. Answered when the user inserts it (`equationEdited` for a Word
    /// equation, `mathTypeEdited` for a MathType object) or closes the editor (`cancelled`); the connection waits
    /// meanwhile.
    EditEquation(EditEquation),
    /// Sets the format new Word and WPS Writer equations are inserted in. Answered with the settings.
    SetInsertFormat { format: EquationFormat },
    /// Converts equations of a document to another format: answered with `equationsConverted`, one result per
    /// equation, in order.
    ConvertEquations(ConvertEquations),
    /// Turns LaTeX written in a document's text into equations of the format the user inserts in: answered with
    /// `latexConverted`, the formulas found in each paragraph and their equations.
    LatexToEquations(LatexToEquations),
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
    /// The equation as the host exports it (as in `editEquation`).
    pub word_open_xml: String,
    pub format: EquationFormat,
    pub display: bool,
    /// The equation's size in points (a MathType equation's own size is read from its data).
    pub font_size_pt: f64,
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

/// One equation after a conversion, or why it was not converted (it stays as it is).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Converted {
    /// One m:oMath to import, at a size in points.
    #[serde(rename_all = "camelCase")]
    WordEquation {
        omml: String,
        font_size_pt: f64,
    },
    /// A MathType object and its picture, as in `mathTypeEdited`.
    #[serde(rename_all = "camelCase")]
    MathType {
        object: String,
        picture: String,
        width_pt: f64,
        height_pt: f64,
        depth_pt: f64,
        font_size_pt: f64,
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
    /// the MathType object), or none for a new equation.
    pub word_open_xml: Option<String>,
    /// The edited equation's format; for a new one, none means the format the user inserts in (`insertFormat` in
    /// the settings).
    pub format: Option<EquationFormat>,
    /// A display equation (its own paragraph) rather than inline.
    pub display: bool,
    /// The document's math font: the result names it on every mathematical run.
    pub math_font: String,
    /// The equation's size in points: the edited equation's, or the text's where a new one goes. (A MathType
    /// equation's own size is in its data; the app reads it from there.)
    pub font_size_pt: f64,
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
    /// The edited equation: one m:oMath to import into the document.
    #[serde(rename_all = "camelCase")]
    EquationEdited {
        omml: String,
        /// The size the user chose in the editor, in points: the add-in gives the equation this size.
        font_size_pt: f64,
    },
    /// The edited equation as a MathType object: the object (an OLE compound file) and its picture (a placeable
    /// WMF), both base64, and the picture's size. The add-in shows the picture at that size and lowers it by
    /// `depthPt` so the equation's baseline sits on the text's.
    #[serde(rename_all = "camelCase")]
    MathTypeEdited {
        object: String,
        picture: String,
        width_pt: f64,
        height_pt: f64,
        depth_pt: f64,
        /// The size the user chose in the editor, in points (the equation's full size).
        font_size_pt: f64,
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
