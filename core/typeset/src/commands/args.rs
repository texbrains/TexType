//! Argument signatures: xparse letters separated by spaces, each with an optional slot kind after `:`. Letters:
//! `m` (required, in braces), `o` (optional, in brackets), `s` (a star), `g` (an optional brace group), `G{<default>}`
//! (an optional brace group, else the default), `t<token>` (an optional token, `t\big`; with several tokens one of
//! them, `t\big\Big`), `d<open><close>` (optional, between the two characters, `d()`).
//!
//! After a letter, `?n` reads it only when argument n is given, `?!n` only when it is not (`d()?!4`: no
//! parentheses after a given fourth argument). A `t` with a command right before an `s` also takes the stars
//! written after the command (`t\ket s`: `\ket*`).
//!
//! Slot kinds: `colspec` (a column specification), `string` (the text as written), `position` (amsmath's `t`, `b` or
//! `c`), `value` (a dimension, number or colour), `delim` (a delimiter), `bbox` (MathJax's box options),
//! `balanced-string` (the text with its braces), `expression`, `math`, `text` (an argument in that mode), `rest` (the
//! rest of the group), `auto` (the mode it stands in); a `*` after the kind: read after the command has set its
//! style or atom (the argument it styles, `m:text*`); none: an argument of the mode it stands in. The first two
//! arguments of an infix command (`\over`) are the parts before and after it.
//!
//! The slots of a package command (siunitx) name how an edited argument is written back into its source:
//! `si-number`, `si-unit`, `si-angle` (as siunitx reads them). Checks of a package form (the form applies only
//! then): `given` (the argument's opening token comes next), `none` (the argument is not given), `bar` (the argument
//! has a `|` of its own, outside braces).

/// One argument of a signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arg<'a> {
    /// the xparse letter with its token or delimiters (`m`, `t\big`, `d()`)
    pub letter: &'a str,
    pub optional: bool,
    pub kind: Option<&'a str>,
    /// the conditions on earlier arguments (`?4`, `?!1?!2`), or ""
    pub when: &'a str,
}

impl<'a> Arg<'a> {
    /// The conditions: (argument number, whether it must be given).
    pub fn conditions(&self) -> impl Iterator<Item = (usize, bool)> + 'a {
        self.when
            .split('?')
            .skip(1)
            .map(|c| match c.strip_prefix('!') {
                Some(n) => (n.parse().unwrap_or(0), false),
                None => (c.parse().unwrap_or(0), true),
            })
    }

    /// The tokens of a `t` (one or several: `\big`, `*`).
    pub fn tokens(&self) -> Vec<&'a str> {
        let mut tokens = Vec::new();
        let rest = self.letter.get(1..).unwrap_or("");
        let mut start = 0;
        let chars: Vec<(usize, char)> = rest.char_indices().collect();
        let mut i = 0;
        while i < chars.len() {
            let (at, ch) = chars[i];
            i += 1;
            if ch == '\\' {
                while i < chars.len() && chars[i].1.is_ascii_alphabetic() {
                    i += 1;
                }
                if i == start + 1 && i < chars.len() {
                    i += 1;
                }
            }
            let end = chars.get(i).map_or(rest.len(), |c| c.0);
            tokens.push(&rest[at..end]);
            start = i;
        }
        tokens
    }
}

/// A letter's conditions at its end (`d()?!4`): the letter and the conditions.
fn split_conditions(word: &str) -> (&str, &str) {
    let mut end = word.len();
    loop {
        let head = &word[..end];
        let digits = head.trim_end_matches(|c: char| c.is_ascii_digit());
        if digits.len() == head.len() || digits.len() < 2 {
            break;
        }
        let before = digits.strip_suffix('!').unwrap_or(digits);
        match before.strip_suffix('?') {
            Some(rest) if !rest.is_empty() => end = rest.len(),
            _ => break,
        }
    }
    (&word[..end], &word[end..])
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
    "given",
    "none",
    "bar",
];

/// Whether `kind` is a slot kind (with its `*`).
pub fn is_slot_kind(kind: &str) -> bool {
    SLOT_KINDS.contains(&kind.strip_suffix('*').unwrap_or(kind))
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
            let (letter, when) = split_conditions(letter);
            let optional = match letter {
                "m" => false,
                "o" | "s" | "g" => true,
                _ if letter.len() > 1 && letter.starts_with('t') => true,
                _ if letter.starts_with('d') && letter.chars().count() == 3 => true,
                _ if letter.starts_with("G{") && letter.ends_with('}') => true,
                _ => return Err(format!("unknown argument {word:?}")),
            };
            Ok(Arg {
                letter,
                optional,
                kind,
                when,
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
                    kind: Some("position"),
                    when: ""
                },
                Arg {
                    letter: "m",
                    optional: false,
                    kind: Some("string"),
                    when: ""
                }
            ]
        );
        assert_eq!(parse("s t\\big d() g").unwrap().len(), 4);
        assert!(parse("x").is_err());
        assert!(parse("m:").is_err());
        assert!(parse("d(").is_err());
        assert!(is_slot_kind("text*") && !is_slot_kind("number"));
        let a = parse("s t\\big\\Big?!1 d[|?!2?!3 G{} d():given").unwrap();
        assert_eq!(a[1].tokens(), vec!["\\big", "\\Big"]);
        assert_eq!(a[1].conditions().collect::<Vec<_>>(), vec![(1, false)]);
        assert_eq!(a[2].letter, "d[|");
        assert_eq!(
            a[2].conditions().collect::<Vec<_>>(),
            vec![(2, false), (3, false)]
        );
        assert_eq!(a[3].letter, "G{}");
        assert_eq!(a[4].kind, Some("given"));
        assert_eq!(parse("t*\\ket").unwrap()[0].tokens(), vec!["*", "\\ket"]);
    }
}
