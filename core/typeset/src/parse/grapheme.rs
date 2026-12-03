//! Splitting a string into graphemes (emoji sequences, flags), as the tokenizer sees them.
//! Ported from ui/kernel/src/kernel/core/grapheme-splitter.ts, quirks included (its slice bounds).

const ZWJ: u32 = 0x200d;

/// The code points of a string: CR LF, CR and FF become LF, NUL becomes U+FFFD.
pub fn string_to_codepoints(s: &str) -> Vec<u32> {
    let chars: Vec<u32> = s.chars().map(|c| c as u32).collect();
    let mut result = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let mut code = chars[i];
        if code == 0x0d && chars.get(i + 1) == Some(&0x0a) {
            code = 0x0a;
            i += 1;
        }
        if code == 0x0d || code == 0x0c {
            code = 0x0a;
        }
        if code == 0 {
            code = 0xfffd;
        }
        result.push(code);
        i += 1;
    }
    result
}

fn is_emoji_combinator(code: Option<u32>) -> bool {
    let Some(code) = code else { return false };
    code == ZWJ
        || (0xfe0e..=0xfe0f).contains(&code)
        || (0x1f3fb..=0x1f3ff).contains(&code)
        || (0x1f9b0..=0x1f9b3).contains(&code)
        || (0xe0020..=0xe007f).contains(&code)
}

fn is_regional_indicator(code: u32) -> bool {
    (0x1f1e6..=0x1f1ff).contains(&code)
}

/// `array.slice(start, end)` with JavaScript's clamping.
fn js_slice(v: &[u32], start: usize, end: usize) -> &[u32] {
    let end = end.min(v.len());
    if start >= end {
        &[]
    } else {
        &v[start..end]
    }
}

fn from_codepoints(cps: &[u32]) -> String {
    cps.iter().filter_map(|&c| char::from_u32(c)).collect()
}

/// The graphemes of a string; every char on its own when the string is all Latin-1.
pub fn split_graphemes(s: &str) -> Vec<String> {
    if s.chars().all(|c| ('\u{20}'..='\u{ff}').contains(&c)) {
        return s.chars().map(|c| c.to_string()).collect();
    }
    let cps = string_to_codepoints(s);
    let mut result = Vec::new();
    let mut index = 0;
    while index < cps.len() {
        let code = cps[index];
        index += 1;
        let next = cps.get(index).copied();
        if next == Some(ZWJ) {
            let base = index - 1;
            index += 2;
            while cps.get(index) == Some(&ZWJ) {
                index += 2;
            }
            result.push(from_codepoints(js_slice(&cps, base, index - base + 1)));
        } else if is_emoji_combinator(next) {
            let base = index - 1;
            while is_emoji_combinator(cps.get(index).copied()) {
                index += if cps[index] == ZWJ { 2 } else { 1 };
            }
            result.push(from_codepoints(js_slice(
                &cps,
                base,
                (2 * index).saturating_sub(base + 1),
            )));
        } else if is_regional_indicator(code) {
            index += 1;
            result.push(from_codepoints(js_slice(&cps, index - 2, 2)));
        } else {
            result.push(from_codepoints(&[code]));
        }
    }
    result
}
