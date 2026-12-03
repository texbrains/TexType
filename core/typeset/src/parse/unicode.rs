//! Unicode characters and their LaTeX: the characters the parser expands (², ℝ, ≤), and the mathematical
//! alphanumeric variants. Ported from ui/kernel/src/kernel/core/unicode.ts.

use super::js::len16;

/// Some Unicode characters and their LaTeX (a later entry for the same character wins, as in the object literal).
pub const UNICODE_TO_LATEX: &[(u32, &str)] = &[
    (0x003c, "\\lt"),
    (0x003e, "\\gt"),
    (0x006f, "o"),
    (0x0026, "\\&"),
    (0x007b, "\\lbrace"),
    (0x007d, "\\rbrace"),
    (0x005b, "\\lbrack"),
    (0x005d, "\\rbrack"),
    (0x003a, "\\colon"),
    (0x00a0, "~"),
    (0x00ac, "\\neg"),
    (0x00b7, "\\cdot"),
    (0x00bc, "\\frac{1}{4}"),
    (0x00bd, "\\frac{1}{2}"),
    (0x00be, "\\frac{3}{4}"),
    (0x2070, "^{0}"),
    (0x2071, "^{i}"),
    (0x00b9, "^{1}"),
    (0x00b2, "^{2}"),
    (0x00b3, "^{3}"),
    (0x2020, "\\dagger"),
    (0x2021, "\\ddagger"),
    (0x2026, "\\ldots"),
    (0x2074, "^{4}"),
    (0x2075, "^{5}"),
    (0x2076, "^{6}"),
    (0x2077, "^{7}"),
    (0x2078, "^{8}"),
    (0x2079, "^{9}"),
    (0x207a, "^{+}"),
    (0x207b, "^{-}"),
    (0x207c, "^{=}"),
    (0x207f, "^{n}"),
    (0x2080, "_{0}"),
    (0x2081, "_{1}"),
    (0x2082, "_{2}"),
    (0x2083, "_{3}"),
    (0x2084, "_{4}"),
    (0x2085, "_{5}"),
    (0x2086, "_{6}"),
    (0x2087, "_{7}"),
    (0x2088, "_{8}"),
    (0x2089, "_{9}"),
    (0x208a, "_{+}"),
    (0x208b, "_{-}"),
    (0x208c, "_{=}"),
    (0x2090, "_{a}"),
    (0x2091, "_{e}"),
    (0x2092, "_{o}"),
    (0x2093, "_{x}"),
    (0x2032, "\\prime"),
    (0x0027, "\\prime"),
    (0x2190, "\\gets"),
    (0x2192, "\\to"),
    (0x25b3, "\\triangle"),
    (0x25bd, "\\triangledown"),
    (0x220b, "\\owns"),
    (0x2217, "\\ast"),
    (0x2223, "\\vert"),
    (0x2225, "\\Vert"),
    (0x2227, "\\land"),
    (0x2228, "\\lor"),
    (0x22c5, "\\cdot"),
    (0x22c8, "\\bowtie"),
    (0x2260, "\\ne"),
    (0x2264, "\\le"),
    (0x2265, "\\ge"),
    (0x22a5, "\\bot"),
    (0x27c2, "\\perp"),
    (0x27f7, "\\biconditional"),
    (0x27f8, "\\impliedby"),
    (0x27f9, "\\implies"),
    (0x27fa, "\\iff"),
    (0x2102, "\\mathbb{C}"),
    (0x2115, "\\mathbb{N}"),
    (0x2119, "\\mathbb{P}"),
    (0x211a, "\\mathbb{Q}"),
    (0x211d, "\\mathbb{R}"),
    (0x2124, "\\mathbb{Z}"),
    (0x210d, "\\mathbb{H}"),
    (0x211c, "\\Re"),
    (0x2111, "\\Im"),
    (0x002a, "\\ast"),
    (0x2b1c, "\\square"),
    (0x25a1, "\\square"),
    (0x2210, "\\coprod"),
    (0x220c, "\\not\\ni"),
    (0x25c7, "\\diamond"),
    (0x228e, "\\uplus"),
    (0x2293, "\\sqcap"),
    (0x2294, "\\sqcup"),
    (0x2240, "\\wr"),
    (0x222e, "\\oint"),
    (0x2022, "\\textbullet"),
    (0x2212, "-"),
    (0x03d2, "\\Upsilon"),
];

/// The LaTeX of a character, from UNICODE_TO_LATEX.
pub fn unicode_to_latex(codepoint: u32) -> Option<&'static str> {
    UNICODE_TO_LATEX
        .iter()
        .rev()
        .find(|(c, _)| *c == codepoint)
        .map(|(_, l)| *l)
}

/// Letters of the mathematical alphanumeric block defined earlier in other blocks.
const MATH_LETTER_EXCEPTIONS: &[(u32, u32)] = &[
    (0x1d455, 0x0210e),
    (0x1d49d, 0x0212c),
    (0x1d4a0, 0x02130),
    (0x1d4a1, 0x02131),
    (0x1d4a3, 0x0210b),
    (0x1d4a4, 0x02110),
    (0x1d4a7, 0x02112),
    (0x1d4a8, 0x02133),
    (0x1d4ad, 0x0211b),
    (0x1d4ba, 0x0212f),
    (0x1d4bc, 0x0210a),
    (0x1d4c4, 0x02134),
    (0x1d506, 0x0212d),
    (0x1d50b, 0x0210c),
    (0x1d50c, 0x02111),
    (0x1d515, 0x0211c),
    (0x1d51d, 0x02128),
    (0x1d53a, 0x02102),
    (0x1d53f, 0x0210d),
    (0x1d545, 0x02115),
    (0x1d547, 0x02119),
    (0x1d548, 0x0211a),
    (0x1d549, 0x0211d),
    (0x1d551, 0x02124),
];

/// A block of mathematical alphanumerics: start, length, the first plain character, style, variant.
struct Block {
    start: u32,
    len: u32,
    offset: u32,
    style: Option<&'static str>,
    variant: Option<&'static str>,
}

const fn b(
    start: u32,
    len: u32,
    offset: u32,
    style: Option<&'static str>,
    variant: Option<&'static str>,
) -> Block {
    Block {
        start,
        len,
        offset,
        style,
        variant,
    }
}

const BOLD: Option<&str> = Some("bold");
const ITALIC: Option<&str> = Some("italic");
const BOLDITALIC: Option<&str> = Some("bolditalic");

const MATH_UNICODE_BLOCKS: &[Block] = &[
    b(0x1d400, 26, 65, BOLD, None),
    b(0x1d41a, 26, 97, BOLD, None),
    b(0x1d6a8, 25, 0x391, BOLD, None),
    b(0x1d6c2, 25, 0x3b1, BOLD, None),
    b(0x1d434, 26, 65, ITALIC, None),
    b(0x1d44e, 26, 97, ITALIC, None),
    b(0x1d6e2, 25, 0x391, ITALIC, None),
    b(0x1d6fc, 25, 0x3b1, ITALIC, None),
    b(0x1d468, 26, 65, BOLDITALIC, None),
    b(0x1d482, 26, 97, BOLDITALIC, None),
    b(0x1d71c, 25, 0x391, BOLDITALIC, None),
    b(0x1d736, 25, 0x3b1, BOLDITALIC, None),
    b(0x1d7ce, 10, 48, BOLD, Some("main")),
    b(0x1d49c, 26, 65, None, Some("script")),
    b(0x1d4b6, 26, 97, None, Some("script")),
    b(0x1d4d0, 26, 65, BOLD, Some("script")),
    b(0x1d4ea, 26, 97, BOLD, Some("script")),
    b(0x1d504, 26, 65, None, Some("fraktur")),
    b(0x1d51e, 26, 97, None, Some("fraktur")),
    b(0x1d56c, 26, 65, BOLD, Some("fraktur")),
    b(0x1d586, 26, 97, BOLD, Some("fraktur")),
    b(0x1d538, 26, 65, None, Some("double-struck")),
    b(0x1d552, 26, 97, None, Some("double-struck")),
    b(0x1d7d8, 10, 48, None, Some("double-struck")),
    b(0x1d670, 26, 65, None, Some("monospace")),
    b(0x1d68a, 26, 97, None, Some("monospace")),
    b(0x1d7f6, 10, 48, None, Some("monospace")),
    b(0x1d5a0, 26, 65, None, Some("sans-serif")),
    b(0x1d5ba, 26, 97, None, Some("sans-serif")),
    b(0x1d5d4, 26, 65, BOLD, Some("sans-serif")),
    b(0x1d5ee, 26, 97, BOLD, Some("sans-serif")),
    b(0x1d608, 26, 65, ITALIC, Some("sans-serif")),
    b(0x1d622, 26, 97, ITALIC, Some("sans-serif")),
    b(0x1d63c, 26, 65, BOLDITALIC, Some("sans-serif")),
    b(0x1d656, 26, 97, BOLDITALIC, Some("sans-serif")),
    b(0x1d756, 25, 0x391, BOLD, Some("sans-serif")),
    b(0x1d770, 25, 0x3b1, BOLD, Some("sans-serif")),
    b(0x1d790, 25, 0x391, BOLDITALIC, Some("sans-serif")),
    b(0x1d7aa, 25, 0x3b1, BOLDITALIC, Some("sans-serif")),
    b(0x1d7e3, 10, 48, None, Some("sans-serif")),
    b(0x1d7ec, 10, 48, BOLD, Some("sans-serif")),
];

fn from_cp(c: u32) -> String {
    char::from_u32(c).map(String::from).unwrap_or_default()
}

/// The character of a variant ('double-struck', 'fraktur'...) and style ('bold'...) of a letter or digit.
pub fn math_variant_to_unicode(
    ch: &str,
    variant: Option<&str>,
    style: Option<&str>,
) -> Option<String> {
    if !ch.chars().any(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let style = style.filter(|s| *s != "up");
    if variant.is_none() && style.is_none() {
        return None;
    }
    let codepoint = ch.chars().next()? as u32;
    for block in MATH_UNICODE_BLOCKS {
        if (variant.is_none() || block.variant == variant)
            && (style.is_none() || block.style == style)
            && codepoint >= block.offset
            && codepoint < block.offset + block.len
        {
            let result = block.start + codepoint - block.offset;
            let mapped = MATH_LETTER_EXCEPTIONS
                .iter()
                .find(|(k, _)| *k == result)
                .map_or(result, |(_, v)| *v);
            return Some(from_cp(mapped));
        }
    }
    Some(ch.to_string())
}

/// The plain character, variant and style of a mathematical alphanumeric character.
pub fn unicode_to_math_variant(
    codepoint: u32,
) -> (String, Option<&'static str>, Option<&'static str>) {
    let mut codepoint = codepoint;
    if !(0x1d400..=0x1d7ff).contains(&codepoint) && !(0x2100..=0x214f).contains(&codepoint) {
        return (from_cp(codepoint), None, None);
    }
    // (the original takes the first character of the exception's decimal key: always '1')
    if MATH_LETTER_EXCEPTIONS.iter().any(|(_, v)| *v == codepoint) {
        codepoint = '1' as u32;
    }
    for block in MATH_UNICODE_BLOCKS {
        if codepoint >= block.start && codepoint < block.start + block.len {
            return (
                from_cp(codepoint - block.start + block.offset),
                block.variant,
                block.style,
            );
        }
    }
    (from_cp(codepoint), None, None)
}

/// The LaTeX of a Unicode character the parser expands in math mode, or None.
pub fn code_point_to_latex(c: &str) -> Option<String> {
    if "{}<>[]$&*#^_%:'\u{2dc}".contains(c) {
        return None;
    }
    if len16(c) > 1 {
        return None;
    }
    let codepoint = c.chars().next().map_or(0, |c| c as u32);
    if let Some(latex) = unicode_to_latex(codepoint) {
        if !latex.is_empty() {
            return Some(latex.to_string());
        }
    }
    // a character whose meaning is a defined command (U+2254 is \coloneq)
    if let Some(command) = char::from_u32(codepoint).and_then(crate::commands::typed_command) {
        return Some(command.to_string());
    }
    let (ch, variant, style) = unicode_to_math_variant(codepoint);
    if variant.is_none() && style.is_none() {
        return None;
    }
    let mut latex = ch;
    latex = match variant {
        Some("double-struck") => format!("\\mathbb{{{latex}}}"),
        Some("fraktur") => format!("\\mathfrak{{{latex}}}"),
        Some("script") => format!("\\mathscr{{{latex}}}"),
        Some("sans-serif") => format!("\\mathsf{{{latex}}}"),
        Some("monospace") => format!("\\mathtt{{{latex}}}"),
        Some("calligraphic") => format!("\\mathcal{{{latex}}}"),
        _ => latex,
    };
    latex = match style {
        Some("bold") => format!("\\mathbf{{{latex}}}"),
        Some("italic") => format!("\\mathit{{{latex}}}"),
        Some("bolditalic") => format!("\\mathbfit{{{latex}}}"),
        _ => latex,
    };
    Some(latex)
}
