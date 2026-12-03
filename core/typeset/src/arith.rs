//! TeX's arithmetic on scaled dimensions (tex.web part 7), ported literally. A "scaled" value is an integer number of
//! sp (1pt = 65536sp); i64 holds every intermediate product the TypeScript engine held exactly in a double.

use std::cell::Cell;

pub const UNITY: i64 = 65536;
pub const TWO: i64 = 131072;
pub const MAX_DIMEN: i64 = 0o7777777777; // 2^30 - 1
pub const NULL_FLAG: i64 = -0o10000000000; // -2^30: "running" rule dimension

thread_local! {
    static ARITH_ERROR: Cell<bool> = const { Cell::new(false) };
    static REMAINDER: Cell<i64> = const { Cell::new(0) };
}

pub fn arith_error() -> bool {
    ARITH_ERROR.with(Cell::get)
}

pub fn reset_arith_error() {
    ARITH_ERROR.with(|e| e.set(false));
}

fn set_error() {
    ARITH_ERROR.with(|e| e.set(true));
}

/// The remainder left by the last x_over_n or xn_over_d.
pub fn remainder() -> i64 {
    REMAINDER.with(Cell::get)
}

fn set_remainder(v: i64) {
    REMAINDER.with(|r| r.set(v));
}

/// Pascal `div`: truncates toward zero (Rust's `/`).
#[inline]
pub fn div(a: i64, b: i64) -> i64 {
    a / b
}

/// Pascal `mod`: the sign follows the dividend (Rust's `%`).
#[inline]
pub fn modulo(a: i64, b: i64) -> i64 {
    a % b
}

#[inline]
pub fn half(x: i64) -> i64 {
    if x & 1 != 0 {
        div(x + 1, 2)
    } else {
        div(x, 2)
    }
}

/// Pascal round(): halves away from zero.
pub fn tex_round(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5).floor() as i64
    } else {
        -((-x + 0.5).floor() as i64)
    }
}

/// JavaScript's Math.round: halves toward +infinity (the TypeScript engine rounds measured metrics this way).
pub fn js_round(x: f64) -> i64 {
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i64
}

pub fn mult_and_add(mut n: i64, mut x: i64, y: i64, max_answer: i64) -> i64 {
    if n < 0 {
        x = -x;
        n = -n;
    }
    if n == 0 {
        return y;
    }
    if x <= div(max_answer - y, n) && -x <= div(max_answer + y, n) {
        return n * x + y;
    }
    set_error();
    0
}

pub fn nx_plus_y(n: i64, x: i64, y: i64) -> i64 {
    mult_and_add(n, x, y, 0o7777777777)
}

pub fn x_over_n(mut x: i64, mut n: i64) -> i64 {
    let mut negative = false;
    if n == 0 {
        set_error();
        set_remainder(x);
        return 0;
    }
    if n < 0 {
        x = -x;
        n = -n;
        negative = true;
    }
    let (result, mut rem) = if x >= 0 {
        (div(x, n), modulo(x, n))
    } else {
        (-div(-x, n), -modulo(-x, n))
    };
    if negative {
        rem = -rem;
    }
    set_remainder(rem);
    result
}

pub fn xn_over_d(mut x: i64, n: i64, d: i64) -> i64 {
    let mut positive = true;
    if x < 0 {
        x = -x;
        positive = false;
    }
    let t = modulo(x, 0o100000) * n;
    let mut u = div(x, 0o100000) * n + div(t, 0o100000);
    let v = modulo(u, d) * 0o100000 + modulo(t, 0o100000);
    if div(u, d) >= 0o100000 {
        set_error();
    } else {
        u = 0o100000 * div(u, d) + div(v, d);
    }
    if positive {
        set_remainder(modulo(v, d));
        u
    } else {
        set_remainder(-modulo(v, d));
        -u
    }
}

/// TeX's round_decimals for k decimal digits (as read by the scanner).
pub fn round_decimals(digits: &[i64]) -> i64 {
    let mut a = 0;
    for &d in digits.iter().rev() {
        a = div(a + d * TWO, 10);
    }
    div(a + 1, 2)
}

fn split_number(text: &str) -> (bool, i64, Vec<i64>) {
    let mut s = text.trim();
    let mut negative = false;
    while let Some(c) = s.chars().next() {
        if c == '-' {
            negative = !negative;
        } else if c != '+' {
            break;
        }
        s = &s[1..];
    }
    let (int_part, frac_part) = s.split_once('.').unwrap_or((s, ""));
    let integer = if int_part.is_empty() {
        0
    } else {
        int_part.parse::<i64>().unwrap_or(0)
    };
    let digits = frac_part.bytes().take(17).map(|b| b as i64 - 48).collect();
    (negative, integer, digits)
}

/// Parse a decimal dimension the way TeX's scanner does ("-1.25" -> sp).
pub fn decimal_to_scaled(text: &str) -> i64 {
    let (negative, integer, digits) = split_number(text);
    let value = integer * UNITY + round_decimals(&digits);
    if negative {
        -value
    } else {
        value
    }
}

/// The font units TeX knows in scan_dimen: em and ex of the current font, pdfTeX's \pdfpxdimen (sp).
pub struct Units {
    pub em: i64,
    pub ex: i64,
    pub px: i64,
}

/// TeX's scan_dimen once the number is read (tex.web 448-461): a decimal constant in a unit.
pub fn scan_dimen(text: &str, unit: &str, units: &Units) -> i64 {
    let (negative, integer, digits) = split_number(text);
    let mut cur_val = integer;
    let mut f = round_decimals(&digits);
    let v = match unit {
        "em" => units.em,
        "ex" => units.ex,
        "px" => units.px,
        _ => 0,
    };
    if v != 0 {
        cur_val = nx_plus_y(cur_val, v, xn_over_d(v, f, UNITY));
    } else if unit == "sp" {
        // the fraction is ignored
    } else {
        let (num, denom) = match unit {
            "in" => (7227, 100),
            "pc" => (12, 1),
            "cm" => (7227, 254),
            "mm" => (7227, 2540),
            "bp" => (7227, 7200),
            "dd" => (1238, 1157),
            "cc" => (14856, 1157),
            _ => (1, 1),
        };
        if num != 1 || denom != 1 {
            cur_val = xn_over_d(cur_val, num, denom);
            f = div(num * f + UNITY * remainder(), denom);
            cur_val += div(f, UNITY);
            f = modulo(f, UNITY);
        }
        cur_val = cur_val * UNITY + f;
    }
    if negative {
        -cur_val
    } else {
        cur_val
    }
}

/// TeX's store_scaled (tex.web 571-572): fix_word `fw` times font size `z` (sp).
pub fn store_scaled(fw: i64, mut z: i64) -> i64 {
    let mut alpha = 16;
    while z >= 0o40000000 {
        z = div(z, 2);
        alpha += alpha;
    }
    let beta = div(256, alpha);
    alpha *= z;
    let u = fw as u32;
    let a = (u >> 24) & 255;
    let b = ((u >> 16) & 255) as i64;
    let c = ((u >> 8) & 255) as i64;
    let d = (u & 255) as i64;
    let sw = div(div(div(d * z, 0o400) + c * z, 0o400) + b * z, beta);
    match a {
        0 => sw,
        255 => sw - alpha,
        _ => panic!("bad fix_word"),
    }
}

/// TeX's print_scaled (tex.web 103): the decimal TeX shows for a dimension.
pub fn print_scaled(mut s: i64) -> String {
    let mut out = String::new();
    if s < 0 {
        out.push('-');
        s = -s;
    }
    out.push_str(&(s / 65536).to_string());
    out.push('.');
    s = 10 * (s % 65536) + 5;
    let mut delta = 10;
    loop {
        if delta > 65536 {
            s = s + 0o100000 - 50000; // round the last digit
        }
        out.push((b'0' + (s / 65536) as u8) as char);
        s = 10 * (s % 65536);
        delta *= 10;
        if s <= delta {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_values_read_and_print_as_tex_does() {
        assert_eq!(decimal_to_scaled("1.2"), 78643);
        assert_eq!(decimal_to_scaled("-0.5"), -32768);
        assert_eq!(print_scaled(78643), "1.2");
        assert_eq!(print_scaled(65536), "1.0");
        assert_eq!(print_scaled(-32768), "-0.5");
        assert_eq!(half(-3), -1);
        assert_eq!(js_round(-2.5), -2);
        assert_eq!(tex_round(-2.5), -3);
    }
}
