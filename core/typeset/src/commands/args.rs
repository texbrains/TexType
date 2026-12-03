//! Argument signatures: xparse letters separated by spaces, each with an optional slot kind after `:`. So far `m`
//! (required, in braces) and `o` (optional, in brackets); the other letters of the design (s, g, t, d, e) come with
//! the entries that need them.
//!
//! Slot kinds: `colspec` (a column specification), `string` (the text as written), `position` (amsmath's `t`, `b` or
//! `c`); none: an argument of the mode it stands in.

/// One argument of a signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arg<'a> {
    pub optional: bool,
    pub kind: Option<&'a str>,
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
            match letter {
                "m" => Ok(Arg {
                    optional: false,
                    kind,
                }),
                "o" => Ok(Arg {
                    optional: true,
                    kind,
                }),
                _ => Err(format!("unknown argument {word:?}")),
            }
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
                    optional: true,
                    kind: Some("position")
                },
                Arg {
                    optional: false,
                    kind: Some("string")
                }
            ]
        );
        assert_eq!(
            parse("m").unwrap(),
            vec![Arg {
                optional: false,
                kind: None
            }]
        );
        assert!(parse("x").is_err());
        assert!(parse("m:").is_err());
    }
}
