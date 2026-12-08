//! The operand of every big operator as one `mrow` (the editor's operand rule, crate::operand):
//! Word's writer makes a native n-ary object of the operator and takes the row after it as its body. An integral's
//! operand runs up to a sign after its differential, a sum's up to a top-level sign; both up to a relation, a
//! separator, a fence closing something opened before the operator, or the end of the row; never ending in a space.

use super::El;
use crate::commands::big_operator;
use crate::operand::{is_differential, is_integral, keep_nested, scope, token_of_operator, Token};

/// Group the operands in the whole tree.
pub fn group(el: &mut El) {
    for kid in &mut el.kids {
        group(kid);
    }
    if is_row(el.name) && el.kids.len() > 1 {
        group_row(&mut el.kids);
    }
}

fn is_row(name: &str) -> bool {
    matches!(
        name,
        "math" | "mrow" | "mstyle" | "msqrt" | "mtd" | "mpadded" | "menclose" | "mphantom"
    )
}

/// The operator of an item that is a big operator (a bare `mo`, or one carrying limits).
fn nary(el: &El) -> Option<&str> {
    let carrier = match el.name {
        "mo" => el,
        "munder" | "mover" | "munderover" | "msub" | "msup" | "msubsup" => el.kids.first()?,
        _ => return None,
    };
    let text = carrier.text.trim();
    // a big operator of the command table (the editor's operand region takes the same)
    (carrier.name == "mo" && !text.is_empty() && text.chars().all(big_operator)).then_some(text)
}

fn token(el: &El, next: Option<&El>) -> Token {
    if el.name == "mspace"
        || el.name == "mstyle" && el.kids.len() == 1 && el.kids[0].name == "mspace"
    {
        return Token::Space;
    }
    let text = el.text.trim();
    if (el.name == "mi" || el.name == "mo") && is_differential(text) {
        return if next.is_some_and(|n| n.name == "mi") {
            Token::Differential
        } else {
            Token::Other
        };
    }
    if el.name != "mo" {
        return Token::Other;
    }
    token_of_operator(text)
}

fn group_row(items: &mut Vec<El>) {
    let tokens: Vec<Token> = (0..items.len())
        .map(|i| token(&items[i], items.get(i + 1)))
        .collect();
    let mut found: Vec<(usize, usize)> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let Some(symbol) = nary(item) else { continue };
        let end = scope(&tokens, i + 1, is_integral(symbol));
        if end > i + 1 {
            found.push((i + 1, end));
        }
    }
    keep_nested(&mut found);
    // the later operands first: an operand holds the operands inside it whole (the spans nest or are apart)
    let mut spans: Vec<(usize, usize)> = found.into_iter().filter(|(f, t)| t > f).collect();
    spans.sort_by_key(|&(f, _)| std::cmp::Reverse(f));
    let mut collapsed: Vec<(usize, usize)> = Vec::new();
    for (from, to) in spans {
        let inside: Vec<(usize, usize)> = collapsed
            .iter()
            .copied()
            .filter(|&(f, t)| f >= from && t <= to)
            .collect();
        let to_now = to - inside.iter().map(|(f, t)| t - f - 1).sum::<usize>();
        let single_row = to_now - from == 1
            && items[from].name == "mrow"
            && matches!(items[from].get("data-mjx-texclass"), None | Some("INNER"));
        if single_row {
            continue;
        }
        let taken: Vec<El> = items.drain(from..to_now).collect();
        items.insert(from, El::new("mrow").with(taken));
        collapsed.retain(|c| !inside.contains(c));
        collapsed.push((from, to));
    }
}
