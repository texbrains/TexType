//! mhchem (\ce and \pu): chemical formulas and physical units written as TeX. A port of mhchem for MathJax and KaTeX
//! (third-party code, ported; Copyright (c) 2011-2015 The MathJax Consortium, 2015-2019 Martin Hensel; Apache
//! License 2.0), with the changes the TypeScript engine made for mhchem.sty v4's spacing and arrows. In and out: the
//! argument of \ce or \pu -> TeX source the parser reads.
//!
//! The parser (state machines over regular-expression patterns) turns the argument into a list of strings and
//! nodes, and the writer turns that list into TeX.

use std::fmt;

/// A regular expression compiled once, `\s` meaning JavaScript's white space.
macro_rules! re {
    ($src:literal) => {{
        static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| {
            regex::Regex::new(&$crate::mhchem::patterns::js_regex($src)).expect("mhchem pattern")
        })
    }};
}

mod machines;
mod parser;
mod patterns;
mod texify;

/// Why an argument has no TeX: the code the original throws (`ExtraCloseMissingOpen` for a stray `}`,
/// `MhchemBugT` for an unknown bond and the like).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error(pub &'static str);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mhchem: {}", self.0)
    }
}

impl std::error::Error for Error {}

/// The TeX for the argument of \ce (`pu` false) or \pu (`pu` true); empty where the argument has an error.
pub fn to_tex(arg: &str, pu: bool) -> String {
    try_to_tex(arg, pu).unwrap_or_default()
}

/// The TeX for the argument of \ce (`pu` false) or \pu (`pu` true), or the error the original throws.
pub fn try_to_tex(arg: &str, pu: bool) -> Result<String, Error> {
    let parsed = parser::go(Some(arg), if pu { "pu" } else { "ce" })?;
    texify::go(&parsed, false)
}

/// A piece of the parser's output: TeX as it is, or a node the writer turns into TeX.
#[derive(Clone, Debug)]
enum Item {
    Str(String),
    Node(Node),
}

#[derive(Clone, Debug)]
enum Node {
    /// An entity: amount, left super- and subscript, element, right sub- and superscript.
    Chemfive {
        a: Vec<Item>,
        b: Vec<Item>,
        p: Vec<Item>,
        o: Vec<Item>,
        q: Vec<Item>,
        d: Vec<Item>,
        d_type: Option<&'static str>,
    },
    Rm(String),
    Text(String),
    RomanNumeral(String),
    StateOfAggregation(Vec<Item>),
    StateOfAggregationSubscript(Vec<Item>),
    Bond(String),
    /// A fraction of two strings (an amount like 1/2).
    Frac(String, String),
    TexMath(String),
    /// frac-ce, overset, underset, underbrace or pu-frac of two lists.
    Two {
        kind: &'static str,
        p1: Vec<Item>,
        p2: Vec<Item>,
    },
    Color(String, Vec<Item>),
    Color0(String),
    Arrow {
        r: String,
        rd: Vec<Item>,
        rq: Vec<Item>,
    },
    Operator(String),
    /// A node known by its kind alone, some with a string.
    Plain {
        kind: String,
        p1: Option<String>,
    },
}
