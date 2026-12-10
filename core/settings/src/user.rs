//! The user's defaults: the style a new formula gets, the format a new Word or WPS Writer equation is inserted in,
//! the equation number format of a document that has none yet, how a MathType equation's double-click is handled,
//! where each window's modules are, the language, and how formulas are recognised in images.

use crate::{Language, WindowLayout};
use formula_format::{Faces, Style};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A setting missing from the file has its default value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserSettings {
    pub style: StyleDefaults,
    /// The format the Word and WPS Writer add-in inserts a new equation in (its ribbon's "Insert as").
    pub insert_format: EquationFormat,
    /// Double-clicking a MathType equation opens our editor; when false, MathType opens it while MathType is
    /// installed (without MathType our editor always opens).
    pub mathtype_double_click_opens_editor: bool,
    /// The number format the user chose last (the add-in's numbering menu): a document gets it with its first numbered
    /// equation (a document with numbers keeps its own).
    pub number_format: NumberFormat,
    /// Each window's layout by the window's name ("editor"): where the user put its modules. Not written while no
    /// window has one, so the file and the add-ins' settings message stay as they were.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layouts: BTreeMap<String, WindowLayout>,
    /// The language of the windows, add-ins and messages. Not written while it follows the system (the default), so
    /// the file and the add-ins' settings message stay as they were.
    #[serde(skip_serializing_if = "Language::follows_system")]
    pub language: Language,
    /// How formulas are recognised in images. Not written while it is the default, so the file and the add-ins'
    /// settings message stay as they were.
    #[serde(skip_serializing_if = "OcrSettings::is_default")]
    pub ocr: OcrSettings,
    /// How typing in a formula behaves. Not written while it is the default, so the file and the add-ins' settings
    /// message stay as they were.
    #[serde(skip_serializing_if = "InputSettings::is_default")]
    pub input: InputSettings,
    /// The key that opens the formula panel while Word, WPS or PowerPoint is in front ("Alt+J": modifiers, then
    /// the key, as Qt writes a key sequence).
    pub panel_shortcut: String,
}

/// The panel's key unless the user chose another (decided 2026-12-09: the left thumb and the right index finger where
/// they rest while typing; Alt+Shift+Z before it switched the input language, Alt+Shift being Windows' own key for that).
pub const DEFAULT_PANEL_SHORTCUT: &str = "Alt+J";

/// Recognition: whether a recognised display formula keeps its equation number (as `\tag`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OcrSettings {
    pub keep_equation_numbers: bool,
}

impl Default for OcrSettings {
    fn default() -> Self {
        OcrSettings {
            keep_equation_numbers: true,
        }
    }
}

impl OcrSettings {
    pub fn is_default(&self) -> bool {
        *self == OcrSettings::default()
    }
}

/// Typing in a formula: the automatic conversions, and which structures the caret leaves by itself once typed in
/// (decided 2026-12-08: a superscript and a subscript are not left by themselves, escapes are on, both switchable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InputSettings {
    /// a word confirmed with Space becomes its command (alpha -> \alpha)
    pub escapes: bool,
    /// units, function names, constants and differentials are set upright as typed
    pub upright: bool,
    pub exit_superscript: bool,
    pub exit_subscript: bool,
    pub exit_accent: bool,
    /// a font command (\mathbf, \mathbb) ends after one character
    pub exit_font_command: bool,
}

impl Default for InputSettings {
    fn default() -> Self {
        InputSettings {
            escapes: true,
            upright: true,
            exit_superscript: false,
            exit_subscript: false,
            exit_accent: true,
            exit_font_command: true,
        }
    }
}

impl InputSettings {
    pub fn is_default(&self) -> bool {
        *self == InputSettings::default()
    }
}

/// How equations are numbered: (1), (1.1), (1-1), (1.1.1) or (1.1-1); the chapter and section numbers come from the
/// document's chapter / section breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NumberFormat {
    Continuous,
    #[default]
    ChapterDot,
    ChapterDash,
    SectionDot,
    SectionDash,
}

/// A format of a Word or WPS Writer equation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EquationFormat {
    /// The host's own equation (OMML).
    #[default]
    WordEquation,
    /// A MathType object (Equation.DSMT4).
    MathType,
}

/// The style of a new formula. The sizes follow the surrounding text unless set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StyleDefaults {
    pub font_profile: String,
    pub faces: Faces,
    pub math_style: String,
    pub cjk_font: String,
    pub color: String,
    pub inline_size_pt: Option<f64>,
    pub display_size_pt: Option<f64>,
}

impl Default for UserSettings {
    fn default() -> Self {
        UserSettings {
            style: StyleDefaults::default(),
            insert_format: EquationFormat::WordEquation,
            mathtype_double_click_opens_editor: true,
            number_format: NumberFormat::ChapterDot,
            layouts: BTreeMap::new(),
            language: Language::System,
            ocr: OcrSettings::default(),
            input: InputSettings::default(),
            panel_shortcut: DEFAULT_PANEL_SHORTCUT.into(),
        }
    }
}

impl Default for StyleDefaults {
    fn default() -> Self {
        let profile = || "profile".to_owned();
        StyleDefaults {
            font_profile: "cm".into(),
            faces: Faces {
                letters: profile(),
                greek: profile(),
                digits: profile(),
            },
            math_style: "default".into(),
            cjk_font: "system".into(),
            color: "#000000".into(),
            inline_size_pt: None,
            display_size_pt: None,
        }
    }
}

impl StyleDefaults {
    /// The complete style of a new formula; `text_size_pt` is the size of the text where it is inserted.
    pub fn style_for(&self, display: bool, text_size_pt: f64) -> Style {
        let configured = if display {
            self.display_size_pt
        } else {
            self.inline_size_pt
        };
        Style {
            font_profile: self.font_profile.clone(),
            faces: self.faces.clone(),
            math_style: self.math_style.clone(),
            cjk_font: self.cjk_font.clone(),
            size_pt: configured.unwrap_or(text_size_pt),
            color: self.color.clone(),
        }
    }
}
