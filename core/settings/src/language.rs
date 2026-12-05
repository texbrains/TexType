//! The language of TexType's windows, add-ins and messages: the system's by default, or Chinese or English as set.

use serde::{Deserialize, Serialize};

/// The language setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Chinese when the system shows Chinese, else English.
    #[default]
    System,
    Zh,
    En,
}

/// The language a text is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextLanguage {
    Zh,
    En,
}

impl Language {
    /// Whether this is the default (it is not written to the file then).
    pub fn follows_system(&self) -> bool {
        *self == Language::System
    }

    /// The language to show; `system_is_chinese` is asked only when the setting follows the system.
    pub fn resolve(self, system_is_chinese: impl FnOnce() -> bool) -> TextLanguage {
        match self {
            Language::Zh => TextLanguage::Zh,
            Language::En => TextLanguage::En,
            Language::System if system_is_chinese() => TextLanguage::Zh,
            Language::System => TextLanguage::En,
        }
    }
}
