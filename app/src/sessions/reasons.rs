//! Why a formula cannot be written, worded for the user: the formula engine's (English) messages in the language the
//! settings resolve to, for the conversion summaries and the editor window alike. One table: an engine message it does
//! not know is passed on as it is.

use settings::TextLanguage;

/// The engine's message start, then its Chinese and English wording; `{}` is the rest of the message (the commands).
const KNOWN: &[(&str, &str, &str)] = &[(
    "Unsupported LaTeX: ",
    "无法识别 LaTeX 命令 {}。",
    "The LaTeX command {} is not known.",
)];

/// `message` in `language`.
pub(super) fn worded(message: &str, language: TextLanguage) -> String {
    for (start, zh, en) in KNOWN {
        match message.strip_prefix(start) {
            Some(rest) if !rest.is_empty() && !rest.contains('\n') => {
                let wording = match language {
                    TextLanguage::Zh => zh,
                    TextLanguage::En => en,
                };
                return wording.replacen("{}", rest, 1);
            }
            _ => {}
        }
    }
    message.to_owned()
}

#[cfg(test)]
mod tests {
    use super::worded;
    use settings::TextLanguage::{En, Zh};

    #[test]
    fn the_engine_s_messages_are_worded_with_the_command() {
        let message = "Unsupported LaTeX: \\nosuchcommand";
        assert_eq!(worded(message, Zh), "无法识别 LaTeX 命令 \\nosuchcommand。");
        assert_eq!(
            worded(message, En),
            "The LaTeX command \\nosuchcommand is not known."
        );
        assert_eq!(
            worded("Unsupported LaTeX: \\def, \\foo", Zh),
            "无法识别 LaTeX 命令 \\def, \\foo。"
        );
        assert_eq!(worded("the object is a Paint", Zh), "the object is a Paint");
    }
}
