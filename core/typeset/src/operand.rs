//! Where a big operator's operand ends (ui/kernel/EDITING.md §4, "operand"): ∫ ∑ ∏ and the rest of the n-ary operators
//! apply to what follows them, and the formula source does not say how far. One rule, for everything that has to know:
//! the editor's operand region (geometry: the L-shaped caret's underline under only the operand while the caret is in
//! it, as AxMath draws it) and the MathML the Word writers get (mathml::operands: the operand a native Word n-ary object
//! holds as its body). It is the rule of the Word writer's loose operand (WordOmmlFromMathMl.NaryLooseOperand): the
//! operand runs up to a relation or a separator, to a fence that closes something opened before the operator, and to
//! the end of the row; a sum also ends at a top-level sign (+ - ± ∓: `∑ aᵢ + b` is (∑ aᵢ) + b); an integral only at
//! one that comes after its differential (`∫ x + 1 dx` holds the plus, `∫ f dx + c` does not).

use crate::commands::{class_of_char, Class};

// the signs that end a sum's operand (the Word writer's rule; other binary operators, × ⊕, do not)
const SIGNS: &str = "+-−±∓";

/// What an item of a row is to the rule: an opening or closing fence, a relation or separator (`Stop`), a sign, the
/// `d` of a differential (followed by its variable), a row's last full stop, spacing (never the operand's last item),
/// or any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Open,
    Close,
    Stop,
    Sign,
    Differential,
    Period,
    Space,
    Other,
}

/// ∫ ∬ ∭ ∮ ∯ ∰ ∱ ∲ ∳ and the extended integrals of Unicode's Supplemental Mathematical Operators: an integral's operand
/// ends after its differential.
pub fn is_integral(symbol: &str) -> bool {
    !symbol.is_empty()
        && symbol.chars().all(|c| {
            ('\u{222b}'..='\u{2233}').contains(&c) || ('\u{2a0b}'..='\u{2a1c}').contains(&c)
        })
}

/// Whether a symbol is the differential d: `d` (math italic or upright) or ⅆ; the caller checks that a variable follows.
pub fn is_differential(text: &str) -> bool {
    text == "d" || text == "ⅆ"
}

/// An operator's token from its text (one character): a full stop, a sign, else by its class in the command table (a
/// fence opening or closing, a relation or punctuation).
pub fn token_of_operator(text: &str) -> Token {
    let mut chars = text.chars();
    let Some(c) = chars.next().filter(|_| chars.next().is_none()) else {
        return Token::Other;
    };
    if c == '.' {
        return Token::Period;
    }
    if SIGNS.contains(c) {
        return Token::Sign;
    }
    match class_of_char(c) {
        Some(Class::Open) => Token::Open,
        Some(Class::Close) => Token::Close,
        Some(Class::Rel | Class::Punct) => Token::Stop,
        _ => Token::Other,
    }
}

/// Where the operand of the operator before `from` ends (the row's items `tokens`, the operand's first at `from`):
/// the operand is the items [from, end). `integral`: the operator is an integral. The operand never ends in spacing.
pub fn scope(tokens: &[Token], from: usize, integral: bool) -> usize {
    let mut depth = 0;
    let mut differential = false;
    let mut i = from;
    while i < tokens.len() {
        match tokens[i] {
            Token::Open => depth += 1,
            Token::Close if depth == 0 => break,
            Token::Close => depth -= 1,
            t if depth == 0 => {
                if t == Token::Stop || t == Token::Period && i == tokens.len() - 1 {
                    break;
                }
                // (an operand has at least one item before a sign ends it: the sign is then its own unary sign)
                if t == Token::Sign && i > from && (!integral || differential) {
                    break;
                }
                if t == Token::Differential {
                    differential = true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    while i > from && tokens[i - 1] == Token::Space {
        i -= 1;
    }
    i
}

/// An operator inside another's operand cannot reach past its end (∑ ∫ f + g dx: the sum ends at the plus). The
/// operands are [from, to) spans of one row, in the order of their operators.
pub fn keep_nested(spans: &mut [(usize, usize)]) {
    for o in 0..spans.len() {
        for n in 0..spans.len() {
            let (outer, inner) = (spans[o], spans[n]);
            if o != n && inner.0 > outer.0 && inner.0 <= outer.1 && inner.1 > outer.1 {
                spans[n].1 = inner.0.max(outer.1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{token_of_operator, Token};
    use crate::commands::big_operator;

    #[test]
    fn every_relation_and_separator_of_the_command_table_ends_an_operand() {
        for stop in ["=", "≤", "⊊", "≲", "⊢", "↦", "∈", ",", ";"] {
            assert_eq!(token_of_operator(stop), Token::Stop, "{stop}");
        }
        // ∥ is \| (a norm bar) as a typed character reads it, not \parallel: it does not end an operand
        assert_eq!(token_of_operator("∥"), Token::Other);
        // a sum's signs end it; other binary operators do not
        assert_eq!(token_of_operator("±"), Token::Sign);
        assert_eq!(token_of_operator("⊕"), Token::Other);
        assert_eq!(token_of_operator("×"), Token::Other);
        assert_eq!(token_of_operator("⟨"), Token::Open);
        assert_eq!(token_of_operator(")"), Token::Close);
    }

    #[test]
    fn the_big_operators_are_the_command_table_s() {
        for op in ['∑', '∫', '⨁', '⨂', '⋃'] {
            assert!(big_operator(op), "{op}");
        }
        // binary operators as LaTeX defines them
        for bin in ['⊔', '⊓', '⊎', '≀', '⨿', '⋒', '⋓'] {
            assert!(!big_operator(bin), "{bin}");
        }
    }
}
