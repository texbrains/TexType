//! An entry's own MathML (phase 2, docs/MATHML.md): only where its character and class, its expansion or its kind
//! do not say what Word must get.

/// An entry's MathML where its character and class, its expansion or its kind are not enough (phase 2, mathml/).
#[derive(Clone, Copy, Debug)]
pub enum MathMl {
    /// one token: for a command without a code point, or one Word must see as another character; `limits`: an
    /// operator whose scripts go under and over it
    Token {
        element: Token,
        text: &'static str,
        limits: bool,
    },
    /// written as this LaTeX (Word's form of a construct only pictures have)
    As(&'static str),
}

/// The token elements of MathML.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Mi,
    Mo,
    Mn,
    Mtext,
}

impl Token {
    pub fn name(self) -> &'static str {
        match self {
            Token::Mi => "mi",
            Token::Mo => "mo",
            Token::Mn => "mn",
            Token::Mtext => "mtext",
        }
    }
}

/// An operator token (`mo`).
pub const fn mo(text: &'static str) -> MathMl {
    MathMl::Token {
        element: Token::Mo,
        text,
        limits: false,
    }
}

/// An operator name with limits under and over it (`\\limsup`).
pub const fn named_operator(text: &'static str) -> MathMl {
    MathMl::Token {
        element: Token::Mo,
        text,
        limits: true,
    }
}

/// An identifier token (`mi`).
pub const fn mi(text: &'static str) -> MathMl {
    MathMl::Token {
        element: Token::Mi,
        text,
        limits: false,
    }
}

/// A text token (`mtext`).
pub const fn mtext(text: &'static str) -> MathMl {
    MathMl::Token {
        element: Token::Mtext,
        text,
        limits: false,
    }
}
