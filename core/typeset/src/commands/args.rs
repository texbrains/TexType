//! Argument signatures: xparse letters separated by spaces, each with an optional slot kind after `:`. Letters:
//! `m` (required, in braces), `o` (optional, in brackets), `s` (a star), `g` (an optional brace group),
//! `t<token>` (an optional token, `t\big`), `d<open><close>` (optional, between the two characters, `d()`).
//!
//! Slot kinds: `colspec` (a column specification), `string` (the text as written), `position` (amsmath's `t`, `b` or
//! `c`), `value` (a dimension, number or colour), `delim` (a delimiter), `bbox` (MathJax's box options),
//! `balanced-string` (the text with its braces), `expression`, `math`, `text` (an argument in that mode), `rest` (the
//! rest of the group), `auto` (the mode it stands in); a `*` after the kind: read after the command has set its
//! style or atom (the argument it styles, `m:text*`); none: an argument of the mode it stands in. The first two
//! arguments of an infix command (`\over`) are the parts before and after it.
//!
//! The slots of a package command (physics, siunitx) name how an edited argument is written back into its
//! source: `matrix(<environment>)` (the content of that matrix environment), `text` (the text of its `\text`
//! group), `si-number`, `si-unit`, `si-angle` (as siunitx reads them).

/// One argument of a signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arg<'a> {
    /// the xparse letter with its token or delimiters (`m`, `t\big`, `d()`)
    pub letter: &'a str,
    pub optional: bool,
    pub kind: Option<&'a str>,
}

/// The slot kinds a signature may name.
const SLOT_KINDS: &[&str] = &[
    "colspec",
    "string",
    "position",
    "value",
    "delim",
    "bbox",
    "balanced-string",
    "expression",
    "math",
    "text",
    "rest",
    "auto",
    "si-number",
    "si-unit",
    "si-angle",
];

/// Whether `kind` is a slot kind (with its `*`, or the environment of a `matrix(...)`).
pub fn is_slot_kind(kind: &str) -> bool {
    let kind = kind.strip_suffix('*').unwrap_or(kind);
    if let Some(environment) = kind
        .strip_prefix("matrix(")
        .and_then(|k| k.strip_suffix(')'))
    {
        return !environment.is_empty();
    }
    SLOT_KINDS.contains(&kind)
}

/// The arguments of a signature, or the first word that is not one.
pub fn parse(signature: &str) -> Result<Vec<Arg<'_>>, String> {
    signature
        .split_whitespace()
        .map(|word| {
            let (letter, kind) = match word.split_once(':') {
                Some((l, k)) if !k.is_empty() => (l, Some(k)),
                Some(_) => return Err(format!("no slot kind after ':' in {word:?}")),
                None => (word, None),
            };
            let optional = match letter {
                "m" => false,
                "o" | "s" | "g" => true,
                _ if letter.len() > 1 && letter.starts_with('t') => true,
                _ if letter.starts_with('d') && letter.chars().count() == 3 => true,
                _ => return Err(format!("unknown argument {word:?}")),
            };
            Ok(Arg {
                letter,
                optional,
                kind,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_read() {
        assert_eq!(parse("").unwrap(), vec![]);
        assert_eq!(
            parse("o:position m:string").unwrap(),
            vec![
                Arg {
                    letter: "o",
                    optional: true,
                    kind: Some("position")
                },
                Arg {
                    letter: "m",
                    optional: false,
                    kind: Some("string")
                }
            ]
        );
        assert_eq!(parse("s t\\big d() g").unwrap().len(), 4);
        assert!(parse("x").is_err());
        assert!(parse("m:").is_err());
        assert!(parse("d(").is_err());
        assert!(is_slot_kind("matrix(pmatrix)") && is_slot_kind("text*"));
        assert!(!is_slot_kind("matrix()") && !is_slot_kind("number"));
    }
}
