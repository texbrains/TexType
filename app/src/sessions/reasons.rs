//! Why a formula cannot be written, worded for the user: the formula engine's (English) messages in the add-ins'
//! language, for the conversion summaries and the editor window alike. One table: an engine message it does not know
//! is passed on as it is.

/// The engine's message start, then its Chinese and English wording; `{}` is the rest of the message (the commands).
const KNOWN: &[(&str, &str, &str)] = &[(
    "Unsupported LaTeX: ",
    "无法识别 LaTeX 命令 {}。",
    "The LaTeX command {} is not known.",
)];

/// `message` in the add-ins' language.
pub(super) fn worded(message: &str) -> String {
    worded_in(message, chinese())
}

fn worded_in(message: &str, chinese: bool) -> String {
    for (start, zh, en) in KNOWN {
        match message.strip_prefix(start) {
            Some(rest) if !rest.is_empty() && !rest.contains('\n') => {
                return (if chinese { zh } else { en }).replacen("{}", rest, 1);
            }
            _ => {}
        }
    }
    message.to_owned()
}

/// Chinese when Windows shows Chinese, as the add-ins' own texts choose (hosts/windows/Shared/Texts.cs).
#[cfg(windows)]
fn chinese() -> bool {
    // SAFETY: a plain Win32 call without arguments.
    let language = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    // the primary language: LANG_CHINESE, Simplified and Traditional
    language & 0x3ff == 0x04
}

/// The Mac add-ins do not talk to the app yet: Chinese, as the editor's default.
#[cfg(not(windows))]
fn chinese() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::worded_in;

    #[test]
    fn the_engine_s_messages_are_worded_with_the_command() {
        let message = "Unsupported LaTeX: \\nosuchcommand";
        assert_eq!(
            worded_in(message, true),
            "无法识别 LaTeX 命令 \\nosuchcommand。"
        );
        assert_eq!(
            worded_in(message, false),
            "The LaTeX command \\nosuchcommand is not known."
        );
        assert_eq!(
            worded_in("Unsupported LaTeX: \\def, \\foo", true),
            "无法识别 LaTeX 命令 \\def, \\foo。"
        );
        assert_eq!(
            worded_in("the object is a Paint", true),
            "the object is a Paint"
        );
    }
}
