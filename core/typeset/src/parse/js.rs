//! JavaScript semantics the parser depends on: string lengths in UTF-16 units, `parseInt`, `parseFloat`,
//! `Number()`, `Number#toString` and the JSON form of numbers.

use serde_json::Value;

/// `s.length`: the length in UTF-16 code units.
pub fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// A number as JSON.stringify writes it and serde_json reads it back: integers as integers, NaN and infinities
/// as null.
pub fn num(n: f64) -> Value {
    if !n.is_finite() {
        return Value::Null;
    }
    if n == n.trunc() && n.abs() < 1e21 {
        if n == 0.0 {
            return Value::from(0u64);
        }
        if n > 0.0 && n <= u64::MAX as f64 {
            return Value::from(n as u64);
        }
        if n < 0.0 && n >= i64::MIN as f64 {
            return Value::from(n as i64);
        }
    }
    serde_json::Number::from_f64(n)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

/// JavaScript's white space and line terminators (StrWhiteSpaceChar).
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `s.trim()`
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `Number.parseInt(s, radix)`; NaN when no digit is read.
pub fn parse_int(s: &str, radix: u32) -> f64 {
    let mut rest = s.trim_start_matches(is_js_space);
    let mut sign = 1.0;
    if let Some(r) = rest.strip_prefix('-') {
        sign = -1.0;
        rest = r;
    } else if let Some(r) = rest.strip_prefix('+') {
        rest = r;
    }
    let mut radix = radix;
    if radix == 0 {
        radix = 10;
        if rest.starts_with("0x") || rest.starts_with("0X") {
            radix = 16;
            rest = &rest[2..];
        }
    } else if radix == 16 && (rest.starts_with("0x") || rest.starts_with("0X")) {
        rest = &rest[2..];
    }
    let mut value = 0.0f64;
    let mut any = false;
    for c in rest.chars() {
        match c.to_digit(radix) {
            Some(d) => {
                value = value * radix as f64 + d as f64;
                any = true;
            }
            None => break,
        }
    }
    if any {
        sign * value
    } else {
        f64::NAN
    }
}

/// `Number.parseFloat(s)`; NaN when no number starts the string.
pub fn parse_float(s: &str) -> f64 {
    let rest = s.trim_start_matches(is_js_space);
    let b = rest.as_bytes();
    let mut i = 0;
    let mut sign = 1.0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        if b[i] == b'-' {
            sign = -1.0;
        }
        i += 1;
    }
    if rest[i..].starts_with("Infinity") {
        return sign * f64::INFINITY;
    }
    let start = i;
    let mut digits = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < b.len() && b[i] == b'.' {
        let save = i;
        i += 1;
        let mut frac = 0;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            frac += 1;
        }
        if digits == 0 && frac == 0 {
            i = save;
        }
        digits += frac;
    }
    if digits == 0 {
        return f64::NAN;
    }
    let mantissa_end = i;
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
    }
    let text = &rest[start..i.max(mantissa_end)];
    let text = if text.starts_with('.') {
        format!("0{text}")
    } else {
        text.to_string()
    };
    let text = text.replace(".e", ".0e").replace(".E", ".0E");
    let text = if text.ends_with('.') {
        format!("{text}0")
    } else {
        text
    };
    sign * text.parse::<f64>().unwrap_or(f64::NAN)
}

/// `Number(s)` for a string.
pub fn to_number(s: &str) -> f64 {
    let t = trim(s);
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(r) = t.strip_prefix(prefix) {
            if r.is_empty() || !r.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return parse_int(r, radix);
        }
    }
    let (sign, body) = match t.as_bytes()[0] {
        b'-' => (-1.0, &t[1..]),
        b'+' => (1.0, &t[1..]),
        _ => (1.0, t),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    let ok = {
        let b = body.as_bytes();
        let mut i = 0;
        let mut digits = 0;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
        if i < b.len() && b[i] == b'.' {
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
                digits += 1;
            }
        }
        if digits > 0 && i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                i += 1;
            }
            let s = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i == s {
                digits = 0;
            }
        }
        digits > 0 && i == b.len()
    };
    if !ok {
        return f64::NAN;
    }
    sign * parse_float(body)
}

/// `String(n)` / `Number#toString()` for a number.
pub fn number_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if n == 0.0 {
        return "0".into();
    }
    let negative = n < 0.0;
    // shortest round-trip digits and exponent
    let e = format!("{:e}", n.abs());
    let (mantissa, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let exp: i32 = exp.parse().unwrap_or(0);
    let k = digits.len() as i32;
    let n10 = exp + 1;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if k <= n10 && n10 <= 21 {
        out.push_str(&digits);
        for _ in 0..(n10 - k) {
            out.push('0');
        }
    } else if 0 < n10 && n10 <= 21 {
        out.push_str(&digits[..n10 as usize]);
        out.push('.');
        out.push_str(&digits[n10 as usize..]);
    } else if -6 < n10 && n10 <= 0 {
        out.push_str("0.");
        for _ in 0..(-n10) {
            out.push('0');
        }
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        let e = n10 - 1;
        out.push(if e >= 0 { '+' } else { '-' });
        out.push_str(&e.abs().to_string());
    }
    out
}

/// `n.toString(radix)` for a non-negative integer.
pub fn int_to_radix(mut n: u64, radix: u32) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut digits = Vec::new();
    while n > 0 {
        digits.push(std::char::from_digit((n % radix as u64) as u32, radix).unwrap_or('0'));
        n /= radix as u64;
    }
    digits.iter().rev().collect()
}

/// `Math.round(x)`: halves round up.
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_javascript() {
        assert_eq!(number_to_string(1.5), "1.5");
        assert_eq!(number_to_string(100.0), "100");
        assert_eq!(number_to_string(1e21), "1e+21");
        assert_eq!(number_to_string(1e-7), "1e-7");
        assert_eq!(number_to_string(0.000001), "0.000001");
        assert_eq!(number_to_string(-2.25), "-2.25");
        assert_eq!(parse_int("3a<space>", 16), 58.0);
        assert!(parse_int("#1", 10).is_nan());
        assert_eq!(parse_float("1.5em"), 1.5);
        assert_eq!(parse_float(".5"), 0.5);
        assert_eq!(parse_float("2."), 2.0);
        assert_eq!(to_number(" 12 "), 12.0);
        assert!(to_number("12pt").is_nan());
    }
}
