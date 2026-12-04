//! The characters and widths MathJax writes where TexType's table has another code point (Word reads MathJax's).

/// The character MathJax writes for a fence or an ordinary bar (`\vert`, `\left\|`).
pub fn fence_char(ch: char) -> char {
    match ch {
        '\u{2223}' => '|',
        '\u{2225}' => '\u{2016}',
        '\\' => '\\',
        _ => word_char(ch),
    }
}

/// Whether MathJax's operator dictionary marks the character stretchy (its `mo` then says `stretchy="false"`).
pub fn stretchy(ch: char) -> bool {
    matches!(ch, '\u{302}' | '\u{303}' | '\u{30c}' | '\u{2190}'..='\u{21ff}' | '\u{27f0}'..='\u{27ff}'
        | '\u{2906}'..='\u{2907}' | '\u{23dc}'..='\u{23e1}' | '\u{2015}' | '\u{203e}')
}

/// The character MathJax writes for a symbol's code point.
pub fn word_char(ch: char) -> char {
    match ch {
        '\u{25a1}' => '◻', // \square, \Box
        '┌' => '⌜',
        '┐' => '⌝',
        '└' => '⌞',
        '┘' => '⌟',
        '\\' => '∖',       // \backslash
        '\u{25a0}' => '◼', // \blacksquare
        '\u{e010}' => '\u{2a87}',
        '\u{e011}' => '\u{2270}',
        '\u{e00c}' => '\u{2268}',
        '\u{e006}' => '\u{2224}',
        '\u{e00f}' => '\u{2a88}',
        '\u{e00e}' => '\u{2271}',
        '\u{e00d}' => '\u{2269}',
        '\u{e007}' => '\u{2226}',
        '\u{e018}' => '\u{2289}',
        '\u{e01b}' => '\u{228b}',
        '\u{e019}' => '\u{2acc}',
        '\u{e016}' => '\u{2288}',
        '\u{e01a}' => '\u{228a}',
        '\u{e017}' => '\u{2acb}',
        _ => ch,
    }
}

/// The `mathvariant` MathJax gives an operator in a math alphabet: its basic variants as they are; the others fall
/// back to the variant its font really draws the operator in (normal).
pub fn operator_variant(variant: &'static str) -> &'static str {
    match variant {
        "bold" | "italic" | "bold-italic" => variant,
        v if v.starts_with("bold") => "bold",
        _ => "normal",
    }
}

/// An accent's character as MathJax writes it, and whether it is marked not stretchy.
pub fn accent(ch: char) -> (char, bool) {
    match ch {
        '\u{2c9}' | '\u{af}' => ('\u{af}', true),  // \bar
        '\u{2ca}' | '\u{b4}' => ('\u{b4}', false), // \acute
        '\u{2cb}' | '`' => ('`', false),           // \grave
        '\u{20d7}' => ('\u{2192}', true),          // \vec
        '^' | '~' | '\u{2c7}' => (ch, true),
        _ => (ch, false),
    }
}

/// A width in em as MathJax writes it (three decimals, no trailing zeros).
pub fn em(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0em".into()
    } else {
        format!("{text}em")
    }
}

/// MathJax's `mathsize` of a font size (1 `\tiny` to 10 `\Huge`).
pub fn size(size: u8) -> &'static str {
    [
        "0.5em", "0.6em", "0.7em", "0.85em", "1em", "1.2em", "1.44em", "1.73em", "2.07em", "2.49em",
    ][usize::from(size.clamp(1, 10) - 1)]
}

/// A character with `\not` before it: its negated character where Unicode has one, else with U+0338.
pub fn negated(text: &str) -> String {
    let mut chars = text.chars();
    let one = chars.next().filter(|_| chars.next().is_none());
    let negated = match one {
        Some('=') => '≠',
        Some('<') => '≮',
        Some('>') => '≯',
        Some('∈') => '∉',
        Some('∋') => '∌',
        Some('≤') => '≰',
        Some('≥') => '≱',
        Some('⊂') => '⊄',
        Some('⊃') => '⊅',
        Some('⊆') => '⊈',
        Some('⊇') => '⊉',
        Some('≡') => '≢',
        Some('∼') => '≁',
        Some('≃') => '≄',
        Some('≅') => '≇',
        Some('≈') => '≉',
        Some('|' | '∣') => '∤',
        Some('∥') => '∦',
        Some('≺') => '⊀',
        Some('≻') => '⊁',
        Some('→') => '↛',
        Some('←') => '↚',
        Some('↔') => '↮',
        Some('⇒') => '⇏',
        Some('⇐') => '⇍',
        Some('⇔') => '⇎',
        Some('∃') => '∄',
        Some('⊢') => '⊬',
        Some('⊨') => '⊭',
        _ => return format!("{text}\u{338}"),
    };
    negated.to_string()
}

/// The character MathJax draws an arrow fill with (`\overrightarrow`, `\xrightarrow`).
pub fn fill_char(fill: &crate::commands::kinds::ArrowFill) -> char {
    use super::kinds::piece_name;
    let char_of = |name: &str| crate::commands::symbol_named(name).and_then(|s| s.char);
    let left = piece_name(&fill[0]).and_then(char_of);
    let right = piece_name(&fill[2]).and_then(char_of);
    let grouped = |piece: &crate::commands::kinds::FillPiece, name: &str| {
        matches!(piece, crate::commands::kinds::FillPiece::Group(p)
            if p.iter().any(|x| matches!(x, crate::commands::kinds::FillPiece::One(n) if *n == name)))
    };
    if grouped(&fill[0], "\\mapstochar") {
        return '↦';
    }
    if grouped(&fill[0], "\\lhook") {
        return '↪';
    }
    if grouped(&fill[2], "\\rhook") {
        return '↩';
    }
    match (left, right) {
        (Some('←'), Some('→')) => '↔',
        (Some('⇐'), Some('⇒')) => '⇔',
        (Some('⟵'), Some('⟶')) => '⟷',
        (Some('⟸'), Some('⟹')) => '⟺',
        (Some(l), None) => l,
        (_, Some(r)) => r,
        (None, None) => match fill[0] {
            crate::commands::kinds::FillPiece::Bar { double: true } => '=',
            _ => '−',
        },
    }
}

/// The character of mathtools' harpoon pairs.
pub fn pair_char(
    upper: &crate::commands::kinds::ArrowFill,
    lower: &crate::commands::kinds::ArrowFill,
) -> char {
    match (fill_char(upper), fill_char(lower)) {
        ('⇀', '↽') => '⇌',
        ('↼', '⇁') => '⇋',
        ('→', '←') => '⇄',
        ('←', '→') => '⇆',
        (u, _) => u,
    }
}

/// How MathJax writes a character typed as itself that its symbol tables do not hold (its `Other`, by the
/// operator dictionary's ranges): the token element, and whether the token is upright (`mathvariant="normal"`).
pub fn other(ch: char) -> (&'static str, bool) {
    const RANGES: &[(u32, u32, &str, bool)] = &[
        (0x0020, 0x007F, "mo", false),
        (0x00A0, 0x00BF, "mo", false),
        (0x00C0, 0x024F, "mi", false),
        (0x02B0, 0x036F, "mo", false),
        (0x0370, 0x1A20, "mi", false),
        (0x1AB0, 0x1AFF, "mo", false),
        (0x1B00, 0x1DBF, "mi", false),
        (0x1DC0, 0x1DFF, "mo", false),
        (0x1E00, 0x1FFF, "mi", false),
        (0x2000, 0x209F, "mo", false),
        (0x2100, 0x214F, "mi", false),
        (0x2150, 0x218F, "mn", false),
        (0x2190, 0x2453, "mo", false),
        (0x2460, 0x24FF, "mn", false),
        (0x2500, 0x27FF, "mo", false),
        (0x2800, 0x28FF, "mtext", false),
        (0x2900, 0x2BFF, "mo", false),
        (0x2C00, 0x2DE0, "mi", false),
        (0x2E00, 0x2E7F, "mo", false),
        (0x2E80, 0x2FDF, "mi", true),
        (0x2FF0, 0x303F, "mo", false),
        (0x3040, 0xA49F, "mi", true),
        (0xA4D0, 0xA82F, "mi", false),
        (0xA830, 0xA83F, "mn", false),
        (0xA840, 0xD7FF, "mi", false),
        (0xF900, 0xFAFF, "mi", true),
        (0xFB00, 0xFDFF, "mi", false),
        (0xFE00, 0xFE6F, "mo", false),
        (0xFE70, 0x100FF, "mi", false),
        (0x10100, 0x1018F, "mn", false),
        (0x10190, 0x123FF, "mi", true),
        (0x12400, 0x1247F, "mn", false),
        (0x12480, 0x1BC9F, "mi", true),
        (0x1BCA0, 0x1D25F, "mo", false),
        (0x1D360, 0x1D37F, "mn", false),
        (0x1D400, 0x1D7CD, "mi", false),
        (0x1D7CE, 0x1D7FF, "mn", false),
        (0x1DF00, 0x1F8FF, "mo", false),
    ];
    let c = ch as u32;
    RANGES
        .iter()
        .find(|(from, to, _, _)| (*from..=*to).contains(&c))
        .map_or(("mo", false), |(_, _, name, normal)| (*name, *normal))
}
