//! The operand of every big operator as one `mrow` (the editor's operand rule, ui/kernel/src/layout/operand-scope.ts):
//! Word's writer makes a native n-ary object of the operator and takes the row after it as its body. An integral's
//! operand runs up to a sign after its differential, a sum's up to a top-level sign; both up to a relation, a
//! separator, a fence closing something opened before the operator, or the end of the row; never ending in a space.

use super::El;

/// The n-ary operators of Word's equations.
const NARY: &str = "∑∏∐∫∬∭∮∯∰∱∲∳⨋⨌⨍⨎⨏⨐⨑⨒⨓⨔⨕⨖⨗⨘⨙⨚⨛⨜⋀⋁⋂⋃";
const OPENERS: &str = "([{⟨⌈⌊";
const CLOSERS: &str = ")]}⟩⌉⌋";
const STOPS: &str = "=<>≤≥≠≈≡∼≃≅∝→←↔⇒⇐⇔↦∈∉⊂⊆⊃⊇≪≫≺≻⩽⩾,;";
const SIGNS: &str = "+-−±∓";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token {
    Open,
    Close,
    Stop,
    Sign,
    Differential,
    Period,
    Space,
    Other,
}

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
    (carrier.name == "mo" && !text.is_empty() && text.chars().all(|c| NARY.contains(c)))
        .then_some(text)
}

fn integral(symbol: &str) -> bool {
    symbol
        .chars()
        .all(|c| ('\u{222b}'..='\u{2233}').contains(&c) || ('\u{2a0b}'..='\u{2a1c}').contains(&c))
}

fn token(el: &El, next: Option<&El>) -> Token {
    if el.name == "mspace"
        || el.name == "mstyle" && el.kids.len() == 1 && el.kids[0].name == "mspace"
    {
        return Token::Space;
    }
    let text = el.text.trim();
    if (el.name == "mi" || el.name == "mo") && (text == "d" || text == "ⅆ") {
        return if next.is_some_and(|n| n.name == "mi") {
            Token::Differential
        } else {
            Token::Other
        };
    }
    if el.name != "mo" {
        return Token::Other;
    }
    let mut chars = text.chars();
    let Some(c) = chars.next().filter(|_| chars.next().is_none()) else {
        return Token::Other;
    };
    if OPENERS.contains(c) {
        Token::Open
    } else if CLOSERS.contains(c) {
        Token::Close
    } else if STOPS.contains(c) {
        Token::Stop
    } else if SIGNS.contains(c) {
        Token::Sign
    } else if c == '.' {
        Token::Period
    } else {
        Token::Other
    }
}

/// Where the operand starting at `from` ends.
fn scope(tokens: &[Token], from: usize, integral: bool) -> usize {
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

fn group_row(items: &mut Vec<El>) {
    let tokens: Vec<Token> = (0..items.len())
        .map(|i| token(&items[i], items.get(i + 1)))
        .collect();
    let mut found: Vec<(usize, usize)> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let Some(symbol) = nary(item) else { continue };
        let end = scope(&tokens, i + 1, integral(symbol));
        if end > i + 1 {
            found.push((i + 1, end));
        }
    }
    // an operator inside another's operand cannot reach past its end
    for o in 0..found.len() {
        for n in 0..found.len() {
            let (outer, inner) = (found[o], found[n]);
            if o != n && inner.0 > outer.0 && inner.0 <= outer.1 && inner.1 > outer.1 {
                found[n].1 = inner.0.max(outer.1);
            }
        }
    }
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
