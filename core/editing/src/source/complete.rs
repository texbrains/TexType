//! The completions of a command typed in the LaTeX source (latexSourceCompletion.ts): the same commands as the
//! formula's candidates, ranked as CodeMirror ranks them (its fuzzy score, then the corpus frequency as the boost), but
//! put in with their arguments: every slot a field the caret visits with Tab, so `\frac` gives `\frac{|}{}`.

use super::normalize::exam_zh_to_stored;
use super::scan::required_arguments;
use crate::completion::{catalogue, frequency, fuzzy_score, native_commands, native_preview};
use std::collections::HashSet;
use std::sync::OnceLock;

/// Where a field starts and ends in a completion's text (its default text between).
pub const FIELD_START: char = '\u{1}';
pub const FIELD_END: char = '\u{2}';

/// A completion: the command it is listed as, what it puts in (fields between `FIELD_START` and `FIELD_END`), what
/// its row draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Completion {
    pub label: String,
    pub text: String,
    pub preview: String,
    boost: f64,
}

/// Environments the catalogue has no template of (`#{..}` a field with its default text).
const EXTRA_ENVIRONMENTS: [(&str, &str); 4] = [
    (
        "aligned",
        "\\begin{aligned}#{} & #{}\\\\ #{} & #{}\\end{aligned}",
    ),
    ("gathered", "\\begin{gathered}#{}\\\\ #{}\\end{gathered}"),
    ("array", "\\begin{array}{#{cc}}#{} & #{}\\end{array}"),
    (
        "smallmatrix",
        "\\begin{smallmatrix}#{} & #{}\\\\ #{} & #{}\\end{smallmatrix}",
    ),
];

/// Big operators are offered bare besides their templates.
const BARE_OPERATORS: [&str; 9] = [
    "\\int", "\\iint", "\\iiint", "\\oint", "\\oiint", "\\oiiint", "\\sum", "\\prod", "\\lim",
];

fn fields(template: &str) -> String {
    template.replace("\\placeholder{}", &format!("{FIELD_START}{FIELD_END}"))
}

/// A command name or an environment's `\begin{name}`.
fn completable(command: &str) -> bool {
    let Some(name) = command.strip_prefix('\\') else {
        return false;
    };
    match name
        .strip_prefix("begin{")
        .and_then(|n| n.strip_suffix('}'))
    {
        Some(env) => !env.is_empty() && env.chars().all(|c| c.is_ascii_alphabetic() || c == '*'),
        None => !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic()),
    }
}

fn options() -> &'static [Completion] {
    static OPTIONS: OnceLock<Vec<Completion>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let mut options = Vec::new();
        let mut seen = HashSet::new();
        let mut push = |label: &str, text: String, preview: String, boost: f64| {
            if seen.insert((label.to_string(), text.clone())) {
                options.push(Completion {
                    label: label.to_string(),
                    text,
                    preview,
                    boost,
                });
            }
        };
        // a command with a template keeps only that form, but for the big operators, which mean something bare too
        let mut templated = HashSet::new();
        for row in catalogue() {
            let name = row.command.trim();
            if !completable(name) {
                continue;
            }
            if row.template.contains("\\placeholder{}") {
                templated.insert(name.to_string());
            }
            // a shared variant ranks after its command's own row
            let tie = if row.exact { 0.002 } else { -0.002 };
            push(
                name,
                fields(&row.template),
                row.preview.clone(),
                frequency(name) + tie + f64::from(row.priority) * 1e-6,
            );
        }
        for name in native_commands() {
            if templated.contains(name) && !BARE_OPERATORS.contains(&name.as_str()) {
                continue;
            }
            let required = required_arguments(&name[1..]);
            let text = format!(
                "{name}{}",
                format!("{{{FIELD_START}{FIELD_END}}}").repeat(required)
            );
            let registered = native_preview(name);
            let preview = if registered != *name {
                registered
            } else {
                let samples: String = ["a", "b", "c", "d"]
                    .iter()
                    .take(required)
                    .map(|s| format!("{{{s}}}"))
                    .collect();
                format!("{name}{samples}")
            };
            push(name, text, preview, frequency(name));
        }
        for (environment, template) in EXTRA_ENVIRONMENTS {
            let label = format!("\\begin{{{environment}}}");
            let text = template_fields(template, |default| {
                format!("{FIELD_START}{default}{FIELD_END}")
            });
            let preview = template_fields(template, |default| {
                if default.is_empty() {
                    "x".into()
                } else {
                    default.into()
                }
            });
            push(&label, text, preview, frequency(&label));
        }
        options
    })
}

/// A template's `#{default}` fields written another way.
fn template_fields(template: &str, field: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find("#{") {
        out.push_str(&rest[..at]);
        let close = rest[at..].find('}').expect("a field is closed") + at;
        out.push_str(&field(&rest[at + 2..close]));
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The completions of a command typed (`typed` with its backslash: `\fr`, `\begin{ma`), best first; none for less
/// than two characters. The previews in the user's spelling are read as the source reads them (`exam_zh`).
pub fn complete(typed: &str, exam_zh: bool) -> Vec<Completion> {
    if typed.chars().count() < 2 {
        return Vec::new();
    }
    let mut found: Vec<(f64, &Completion)> = options()
        .iter()
        .filter_map(|o| fuzzy_score(&o.label, typed).map(|score| (score + o.boost, o)))
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.label.cmp(&b.1.label)));
    found
        .into_iter()
        .map(|(_, o)| Completion {
            preview: if exam_zh {
                exam_zh_to_stored(&o.preview)
            } else {
                o.preview.clone()
            },
            ..o.clone()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_comes_with_its_argument_fields() {
        let frac = complete("\\fra", false);
        assert_eq!(frac[0].label, "\\frac");
        assert_eq!(frac[0].text, "\\frac{\u{1}\u{2}}{\u{1}\u{2}}");
        let array = complete("\\begin{arr", false);
        assert!(array
            .iter()
            .any(|c| c.text == "\\begin{array}{\u{1}cc\u{2}}\u{1}\u{2} & \u{1}\u{2}\\end{array}"));
        assert!(complete("\\", false).is_empty());
    }

    #[test]
    fn only_formula_commands_are_offered() {
        for typed in ["\\hli", "\\def", "\\setl", "\\place"] {
            let labels: Vec<String> = complete(typed, false)
                .into_iter()
                .map(|c| c.label)
                .collect();
            for refused in ["\\hline", "\\def", "\\setlength", "\\placeholder"] {
                assert!(!labels.iter().any(|l| l == refused), "{typed}: {labels:?}");
            }
        }
    }
}
