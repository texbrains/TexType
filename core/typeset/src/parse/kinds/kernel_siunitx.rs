//! siunitx (v3) numbers, units and quantities with the package's default options, as it prints them in math
//! mode: numbers parsed and formatted (digit groups of three from five digits on, e-notation as x 10^n, compact
//! uncertainty, an explicit + dropped), units upright with a thin space between them, \per as a negative power,
//! and a thin space between number and unit (none before \degree, \arcminute, \arcsecond). Ported from
//! ui/kernel/src/kernel/latex-commands/kernel-siunitx.ts (the siunitx readings of crate::commands::Reading).

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::{Captures, Regex};

use super::kernel_xparse::{Cursor, XArgs, JS_SPACE};
use crate::commands::Reading;
use crate::parse::js::trim;

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(&pattern.replace("{S}", JS_SPACE)).expect("siunitx pattern"))
}

/// `s.replace(/\s+/g, '')`
fn strip_spaces(s: &str) -> String {
    s.chars()
        .filter(|&c| !crate::parse::js::is_js_space(c))
        .collect()
}

// numbers

fn number_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    re(
        &RE,
        r"^(\\pm|\+-|[-+])?([0-9]*)(?:[.,]([0-9]*))?(?:\(([0-9]+(?:[.,][0-9]+)?)\))?(?:(?:\\pm|\+-)([0-9]*(?:[.,][0-9]*)?))?(?:[eEdD]([-+]?[0-9]+))?$",
    )
}

/// `s.replace(/^0+(?=\d)/, '')` on a string of digits.
fn strip_zeros(s: &str) -> &str {
    let mut s = s;
    while s.len() > 1 && s.starts_with('0') && s.as_bytes()[1].is_ascii_digit() {
        s = &s[1..];
    }
    s
}

/// Digits in groups of three (siunitx group-digits, group-minimum-digits = 5).
fn group_digits(digits: &str, from_left: bool) -> String {
    if digits.len() < 5 {
        return digits.to_string();
    }
    let mut groups: Vec<&str> = Vec::new();
    if from_left {
        let mut i = 0;
        while i < digits.len() {
            groups.push(&digits[i..(i + 3).min(digits.len())]);
            i += 3;
        }
    } else {
        let mut i = digits.len();
        while i > 0 {
            groups.insert(0, &digits[i.saturating_sub(3)..i]);
            i = i.saturating_sub(3);
        }
    }
    groups.join("\\,")
}

/// A number as siunitx prints it; the input as it is when it is not a number siunitx reads.
pub fn format_number(input: &str) -> String {
    let text = strip_spaces(input);
    let text = match text.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
        Some(inner) => inner.to_string(),
        None => text,
    };
    let Some(m) = number_re().captures(&text) else {
        return input.to_string();
    };
    let get = |i: usize| m.get(i).map(|g| g.as_str());
    let (sign, whole, decimal, paren, pm, exponent) = (
        get(1).unwrap_or(""),
        get(2).unwrap_or(""),
        get(3),
        get(4),
        get(5),
        get(6),
    );
    if whole.is_empty() && decimal.is_none() && exponent.is_none() {
        return input.to_string();
    }
    let mut out = String::from(match sign {
        "-" => "-",
        "+" | "" => "",
        _ => "\\pm",
    });
    let has_mantissa = !whole.is_empty() || decimal.is_some_and(|d| !d.is_empty());
    if has_mantissa {
        let integer = strip_zeros(whole);
        let integer = if integer.is_empty() { "0" } else { integer };
        out += &group_digits(integer, false);
        if let Some(d) = decimal.filter(|d| !d.is_empty()) {
            out += &format!(".{}", group_digits(d, true));
        }
        if let Some(u) = paren {
            out += &format!("({})", u.replacen(',', ".", 1));
        } else if let Some(u) = pm.filter(|u| !u.is_empty()) {
            // uncertainty-mode = compact: the uncertainty in units of the last digit
            let places = decimal.map_or(0, str::len);
            let mut parts = u.split(['.', ',']);
            let u_whole = parts.next().unwrap_or("");
            let u_decimal = parts.next().unwrap_or("");
            if u_decimal.len() <= places {
                let padded = format!("{u_whole}{u_decimal:0<places$}");
                out += &format!("({})", strip_zeros(&padded));
            } else {
                out += &format!("\\pm {}", u.replacen(',', ".", 1));
            }
        }
    }
    if let Some(e) = exponent {
        let e = e.strip_prefix('+').unwrap_or(e);
        let (minus, digits) = match e.strip_prefix('-') {
            Some(d) => ("-", d),
            None => ("", e),
        };
        let power = format!("{minus}{}", strip_zeros(digits));
        out += &if has_mantissa {
            format!("\\times 10^{{{power}}}")
        } else {
            format!("10^{{{power}}}")
        };
    }
    out
}

/// An edited number slot back to siunitx input.
pub(super) fn write_number(latex: &str, _kind: &str) -> String {
    static TIMES: OnceLock<Regex> = OnceLock::new();
    static REST: OnceLock<Regex> = OnceLock::new();
    let s = re(&TIMES, r"\\times{S}*10\^\{?(-?[0-9]+)\}?").replace_all(latex, "e${1}");
    let s = s.replace("\\pm", "+-");
    re(&REST, r"\\[,;: ]|{S}+|[{}]")
        .replace_all(&s, "")
        .into_owned()
}

// units

fn prefix(name: &str) -> Option<&'static str> {
    Some(match name {
        "quecto" => "q",
        "ronto" => "r",
        "yocto" => "y",
        "zepto" => "z",
        "atto" => "a",
        "femto" => "f",
        "pico" => "p",
        "nano" => "n",
        "micro" => "\\text{\u{b5}}",
        "milli" => "m",
        "centi" => "c",
        "deci" => "d",
        "deca" | "deka" => "da",
        "hecto" => "h",
        "kilo" => "k",
        "mega" => "M",
        "giga" => "G",
        "tera" => "T",
        "peta" => "P",
        "exa" => "E",
        "zetta" => "Z",
        "yotta" => "Y",
        "ronna" => "R",
        "quetta" => "Q",
        _ => return None,
    })
}

/// A unit: its symbol, or a prefix and a symbol (the abbreviations: \km = \kilo\metre).
#[derive(Clone, Debug)]
enum Unit {
    Symbol(&'static str),
    Prefixed(&'static str, &'static str),
}

fn units() -> &'static HashMap<String, Unit> {
    static UNITS: OnceLock<HashMap<String, Unit>> = OnceLock::new();
    UNITS.get_or_init(|| {
        let mut u: HashMap<String, Unit> = HashMap::new();
        for &(name, symbol) in &[
            ("metre", "m"),
            ("meter", "m"),
            ("gram", "g"),
            ("second", "s"),
            ("ampere", "A"),
            ("kelvin", "K"),
            ("mole", "mol"),
            ("candela", "cd"),
            ("becquerel", "Bq"),
            ("degreeCelsius", "{}^{\\circ}\\mathrm{C}"),
            ("coulomb", "C"),
            ("farad", "F"),
            ("gray", "Gy"),
            ("hertz", "Hz"),
            ("henry", "H"),
            ("joule", "J"),
            ("katal", "kat"),
            ("lumen", "lm"),
            ("lux", "lx"),
            ("newton", "N"),
            ("ohm", "\\Omega"),
            ("pascal", "Pa"),
            ("radian", "rad"),
            ("siemens", "S"),
            ("sievert", "Sv"),
            ("steradian", "sr"),
            ("tesla", "T"),
            ("volt", "V"),
            ("watt", "W"),
            ("weber", "Wb"),
            ("astronomicalunit", "au"),
            ("bel", "B"),
            ("dalton", "Da"),
            ("day", "d"),
            ("electronvolt", "eV"),
            ("hectare", "ha"),
            ("hour", "h"),
            ("litre", "L"),
            ("liter", "L"),
            ("minute", "min"),
            ("neper", "Np"),
            ("tonne", "t"),
            ("arcminute", "{}^{\\prime}"),
            ("arcsecond", "{}^{\\prime\\prime}"),
            ("degree", "{}^{\\circ}"),
            ("percent", "\\%"),
            ("angstrom", "\\mathring{\\mathrm{A}}"),
            ("atomicmassunit", "u"),
            ("bar", "bar"),
            ("barn", "b"),
            ("knot", "kn"),
            ("mmHg", "mmHg"),
            ("nauticalmile", "M"),
            ("bit", "bit"),
            ("byte", "B"),
        ] {
            u.insert(name.into(), Unit::Symbol(symbol));
        }
        u.insert("kilogram".into(), Unit::Prefixed("kilo", "g"));
        u.insert("decibel".into(), Unit::Prefixed("deci", "B"));
        // the abbreviations of siunitx (only inside a unit argument)
        for &(unit, symbol, prefixes) in &[
            ("A", "A", "pnumk"),
            ("Hz", "Hz", "mkMGT"),
            ("mol", "mol", "fpnumk"),
            ("V", "V", "pnumk"),
            ("l", "L", "hmu"),
            ("L", "L", "hmu"),
            ("g", "g", "fpnumk"),
            ("W", "W", "numkMG"),
            ("J", "J", "umk"),
            ("eV", "eV", "mkMGT"),
            ("m", "m", "pnumcdk"),
            ("K", "K", ""),
            ("dB", "dB", ""),
            ("F", "F", "fpnum"),
            ("H", "H", "fpnum"),
            ("C", "C", "num"),
            ("T", "T", "um"),
            ("N", "N", "mkM"),
            ("Pa", "Pa", "kMG"),
            ("s", "s", "afpnum"),
        ] {
            u.entry(unit.into()).or_insert(Unit::Symbol(symbol));
            for p in prefixes.chars() {
                let name = match p {
                    'p' => "pico",
                    'n' => "nano",
                    'u' => "micro",
                    'm' => "milli",
                    'k' => "kilo",
                    'f' => "femto",
                    'M' => "mega",
                    'G' => "giga",
                    'T' => "tera",
                    'h' => "hecto",
                    'c' => "centi",
                    'd' => "deci",
                    _ => "atto",
                };
                u.insert(format!("{p}{unit}"), Unit::Prefixed(name, symbol));
            }
        }
        u.insert("ohm".into(), Unit::Symbol("\\Omega"));
        u.insert("mohm".into(), Unit::Prefixed("milli", "\\Omega"));
        u.insert("kohm".into(), Unit::Prefixed("kilo", "\\Omega"));
        u.insert("Mohm".into(), Unit::Prefixed("mega", "\\Omega"));
        u.insert("kWh".into(), Unit::Symbol("\\mathrm{kW}\\,\\mathrm{h}"));
        u
    })
}

/// `/^[A-Za-z]+$/`
fn plain(symbol: &str) -> bool {
    !symbol.is_empty() && symbol.bytes().all(|b| b.is_ascii_alphabetic())
}

fn upright(symbol: &str) -> String {
    if plain(symbol) {
        format!("\\mathrm{{{symbol}}}")
    } else {
        symbol.to_string()
    }
}

/// A prefixed unit's symbol: letters together in one \mathrm.
fn unit_symbol(prefix: &str, symbol: &str) -> String {
    if !prefix.is_empty() && plain(prefix) && plain(symbol) {
        return format!("\\mathrm{{{prefix}{symbol}}}");
    }
    upright(prefix) + &upright(symbol)
}

struct UnitPart {
    symbol: String,
    power: String,
    per: bool,
    qualifier: Option<String>,
}

/// siunitx units in math: the LaTeX, and whether the number takes no space before them.
pub fn format_unit(input: &str) -> (String, bool) {
    static TOKENS: OnceLock<Regex> = OnceLock::new();
    static COMMAND: OnceLock<Regex> = OnceLock::new();
    let text = trim(input);
    if !text.contains('\\') {
        return (literal_unit(text), false);
    }
    // commands with their brace argument, groups, characters (`.` and `\S` as JavaScript reads them)
    let tokens = re(
        &TOKENS,
        r"\\[a-zA-Z]+{S}*(?:\{[^{}]*\})?|\\[^\n\r\x{2028}\x{2029}]|\{[^{}]*\}|[^\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]",
    );
    let command = re(&COMMAND, r"^\\([a-zA-Z]+){S}*(?:\{([^{}]*)\})?$");
    let mut parts: Vec<UnitPart> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut prefix_text = String::new();
    let mut pending_power = String::new();
    let mut per = false;
    for token in tokens.find_iter(text).map(|m| m.as_str()) {
        let m = command.captures(token);
        let name = m.as_ref().and_then(|m| m.get(1)).map(|g| g.as_str());
        let arg = m.as_ref().and_then(|m| m.get(2)).map(|g| g.as_str());
        let has_last = !parts.is_empty();
        match (name, arg) {
            (Some("per"), _) => per = true,
            (Some("square"), _) => pending_power = "2".into(),
            (Some("cubic"), _) => pending_power = "3".into(),
            (Some("raiseto"), Some(a)) => pending_power = trim(a).into(),
            (Some("squared"), _) if has_last => set_last(&mut parts, |p| p.power = "2".into()),
            (Some("cubed"), _) if has_last => set_last(&mut parts, |p| p.power = "3".into()),
            (Some("tothe"), Some(a)) if has_last => {
                set_last(&mut parts, |p| p.power = trim(a).into())
            }
            (Some("of"), Some(a)) if has_last => {
                set_last(&mut parts, |p| p.qualifier = Some(trim(a).into()))
            }
            (Some("highlight"), _) | (Some("cancel"), _) => {}
            (Some(n), _) if prefix(n).is_some() => prefix_text += prefix(n).unwrap_or(""),
            (Some(n), _) if units().contains_key(n) => {
                let symbol = match &units()[n] {
                    Unit::Symbol(s) => unit_symbol(&prefix_text, s),
                    Unit::Prefixed(p, s) => {
                        unit_symbol(&format!("{prefix_text}{}", prefix(p).unwrap_or("")), s)
                    }
                };
                parts.push(UnitPart {
                    symbol,
                    power: power_or_one(&pending_power),
                    per,
                    qualifier: None,
                });
                names.push(n.to_string());
                prefix_text.clear();
                pending_power.clear();
                per = false;
            }
            _ => {
                // a command or character siunitx does not know as a unit: as written
                let inner = token
                    .strip_prefix('{')
                    .and_then(|t| t.strip_suffix('}'))
                    .filter(|t| !t.contains(['\n', '\r', '\u{2028}', '\u{2029}']))
                    .unwrap_or(token);
                parts.push(UnitPart {
                    symbol: upright(inner),
                    power: power_or_one(&pending_power),
                    per,
                    qualifier: None,
                });
                names.push(String::new());
                prefix_text.clear();
                pending_power.clear();
                per = false;
            }
        }
    }
    let latex = parts
        .iter()
        .map(|p| {
            let sub = p
                .qualifier
                .as_ref()
                .filter(|q| !q.is_empty())
                .map(|q| format!("_{{\\mathrm{{{q}}}}}"))
                .unwrap_or_default();
            let exponent = if p.per {
                if p.power == "1" {
                    "-1".to_string()
                } else {
                    format!("-{}", p.power)
                }
            } else if p.power == "1" {
                String::new()
            } else {
                p.power.clone()
            };
            if exponent.is_empty() {
                format!("{}{sub}", p.symbol)
            } else {
                format!("{}{sub}^{{{exponent}}}", p.symbol)
            }
        })
        .collect::<Vec<_>>()
        .join("\\,");
    let no_space =
        names.len() == 1 && matches!(names[0].as_str(), "degree" | "arcminute" | "arcsecond");
    (latex, no_space)
}

fn set_last(parts: &mut [UnitPart], f: impl FnOnce(&mut UnitPart)) {
    if let Some(p) = parts.last_mut() {
        f(p);
    }
}

fn power_or_one(pending: &str) -> String {
    if pending.is_empty() {
        "1".into()
    } else {
        pending.into()
    }
}

/// Literal units (`kg.m/s^2`): letters upright, `.` and `~` the inter-unit thin space, the rest as written.
fn literal_unit(text: &str) -> String {
    static LETTERS: OnceLock<Regex> = OnceLock::new();
    static SPACES: OnceLock<Regex> = OnceLock::new();
    let letters = re(&LETTERS, r"[A-Za-z]+");
    let s = letters.replace_all(text, |c: &Captures| {
        let m = c.get(0).expect("match");
        if m.start() > 0 && text.as_bytes()[m.start() - 1] == b'\\' {
            m.as_str().to_string()
        } else {
            format!("\\mathrm{{{}}}", m.as_str())
        }
    });
    re(&SPACES, r"(^|[^\\])[.~]")
        .replace_all(&s, "${1}\\,")
        .into_owned()
}

/// An edited unit slot back to siunitx (literal) input.
pub(super) fn write_unit(latex: &str, _kind: &str) -> String {
    static MATHRM: OnceLock<Regex> = OnceLock::new();
    let s = re(&MATHRM, r"\\mathrm\{([^{}]*)\}").replace_all(latex, "${1}");
    strip_spaces(&s.replace("\\,", "."))
}

/// An edited angle slot back to siunitx input.
pub(super) fn write_angle(latex: &str, _kind: &str) -> String {
    let s = latex
        .replace("{}^{\\circ}", ";")
        .replace("{}^{\\prime\\prime}", "")
        .replace("{}^{\\prime}", ";");
    strip_spaces(&s).trim_end_matches(';').to_string()
}

// commands

/// siunitx's options `[...]`: kept in the source, the defaults are used.
fn options(c: &mut Cursor, a: &mut XArgs) {
    a.o(c);
}

fn number_slot(a: &mut XArgs, n: usize) -> String {
    let display = format_number(&a.source(n));
    a.slot_as(n, &display)
}

/// A number argument (kind si-number).
fn number_arg(c: &mut Cursor, a: &mut XArgs) -> usize {
    a.m_kind(c, "si-number")
}

/// \qty{<number>}{<unit>} (also \SI, with v2's pre-unit option).
pub fn quantity(c: &mut Cursor, a: &mut XArgs) -> String {
    options(c, a);
    let n = number_arg(c, a);
    let pre_unit = a.o(c);
    let u = a.m_kind(c, "si-unit");
    let (unit_latex, no_space) = format_unit(&a.source(u));
    let unit = a.slot_as(u, &unit_latex);
    let pre = match pre_unit {
        None => String::new(),
        Some(p) => {
            let display = format_unit(&a.source(p)).0;
            format!("{}\\,", a.slot_as(p, &display))
        }
    };
    let number = number_slot(a, n);
    format!("{pre}{number}{}{unit}", if no_space { "" } else { "\\," })
}

/// A list argument `1;2;3`, each item a slot (kind si-number).
fn list_items(c: &mut Cursor, a: &mut XArgs) -> Vec<usize> {
    let Some(text) = c.scan_group() else {
        return vec![a.m_kind(c, "si-number")];
    };
    a.literal("{");
    let mut slots = Vec::new();
    for (i, item) in text.split(';').enumerate() {
        if i > 0 {
            a.literal(";");
        }
        slots.push(a.add("", item, "", "si-number"));
    }
    a.literal("}");
    slots
}

/// siunitx lists: list-separator `, `, list-final-separator and list-pair-separator ` and `.
fn list(parts: &[String]) -> String {
    if parts.len() <= 1 {
        return parts.concat();
    }
    let last = parts.len() - 1;
    format!(
        "{}\\ \\text{{and}}\\ {}",
        parts[..last].join(",\\ "),
        parts[last]
    )
}

fn num(c: &mut Cursor, a: &mut XArgs) -> String {
    options(c, a);
    let n = number_arg(c, a);
    number_slot(a, n)
}

fn num_list(c: &mut Cursor, a: &mut XArgs) -> String {
    options(c, a);
    let items = list_items(c, a);
    let parts: Vec<String> = items.into_iter().map(|n| number_slot(a, n)).collect();
    list(&parts)
}

fn quantity_list(c: &mut Cursor, a: &mut XArgs) -> String {
    options(c, a);
    let items = list_items(c, a);
    let u = a.m_kind(c, "si-unit");
    let (unit, no_space) = format_unit(&a.source(u));
    // list-units = repeat: the unit after each number (its slot after the first)
    let parts: Vec<String> = items
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            let number = number_slot(a, n);
            let shown = if i == 0 {
                a.slot_as(u, &unit)
            } else {
                format!("{{{unit}}}")
            };
            format!("{number}{}{shown}", if no_space { "" } else { "\\," })
        })
        .collect();
    list(&parts)
}

/// siunitx ranges: range-phrase ` to `, range-units = repeat.
fn num_range(c: &mut Cursor, a: &mut XArgs) -> String {
    options(c, a);
    let from = number_arg(c, a);
    let to = number_arg(c, a);
    let from = number_slot(a, from);
    let to = number_slot(a, to);
    format!("{from}\\ \\text{{to}}\\ {to}")
}

fn quantity_range(c: &mut Cursor, a: &mut XArgs) -> String {
    options(c, a);
    let from = number_arg(c, a);
    let to = number_arg(c, a);
    let u = a.m_kind(c, "si-unit");
    let (unit, no_space) = format_unit(&a.source(u));
    let space = if no_space { "" } else { "\\," };
    let from = number_slot(a, from);
    let unit_slot = a.slot_as(u, &unit);
    let to = number_slot(a, to);
    format!("{from}{space}{unit_slot}\\ \\text{{to}}\\ {to}{space}{{{unit}}}")
}

fn unit_command(c: &mut Cursor, a: &mut XArgs) -> String {
    options(c, a);
    let n = a.m_kind(c, "si-unit");
    let unit = format_unit(&a.source(n)).0;
    a.slot_as(n, &unit)
}

/// \ang{d;m;s}: each part with its sign as a superscript (no space before it).
fn angle(c: &mut Cursor, a: &mut XArgs) -> String {
    options(c, a);
    let n = a.m_kind(c, "si-angle");
    let marks = ["{}^{\\circ}", "{}^{\\prime}", "{}^{\\prime\\prime}"];
    let display: String = a
        .source(n)
        .split(';')
        .take(3)
        .enumerate()
        .map(|(i, part)| {
            if trim(part).is_empty() {
                String::new()
            } else {
                format_number(part) + marks[i]
            }
        })
        .collect();
    a.slot_as(n, &display)
}

/// A siunitx reading at the cursor, or None if the reading is not siunitx's (or, strict, the input is no number
/// and unit).
pub fn read(reading: &Reading, c: &mut Cursor, a: &mut XArgs) -> Option<String> {
    Some(match *reading {
        Reading::Number => num(c, a),
        Reading::NumberUnit { strict } => {
            if strict && !is_quantity(c) {
                return None;
            }
            quantity(c, a)
        }
        Reading::Unit => unit_command(c, a),
        Reading::Angle => angle(c, a),
        Reading::NumberList => num_list(c, a),
        Reading::NumberUnitList => quantity_list(c, a),
        Reading::NumberRange => num_range(c, a),
        Reading::NumberUnitRange => quantity_range(c, a),
        _ => return None,
    })
}

/// Whether `\qty` here is siunitx's: `[options]{<number>}{<unit>}`. Every other form is physics' \quantity.
pub fn is_quantity(c: &Cursor) -> bool {
    let mut probe = *c;
    probe.scan_delimited("[", "]");
    let Some(number) = probe.scan_group() else {
        return false;
    };
    if probe.scan_group().is_none() {
        return false;
    }
    let text = strip_spaces(&number);
    text.bytes().any(|b| b.is_ascii_digit()) && number_re().is_match(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_siunitx_prints_them() {
        assert_eq!(format_number("12345.678901"), "12\\,345.678\\,901");
        assert_eq!(format_number("1e3"), "1\\times 10^{3}");
        assert_eq!(format_number("e-03"), "10^{-3}");
        assert_eq!(format_number("1.23+-0.04"), "1.23(4)");
        assert_eq!(format_number("1.2+-0.04"), "1.2\\pm 0.04");
        assert_eq!(format_number("007"), "7");
        assert_eq!(format_number("x"), "x");
    }

    #[test]
    fn units_print_upright() {
        assert_eq!(
            format_unit("\\kilo\\metre\\per\\second").0,
            "\\mathrm{km}\\,\\mathrm{s}^{-1}"
        );
        assert_eq!(
            format_unit("kg.m/s^2").0,
            "\\mathrm{kg}\\,\\mathrm{m}/\\mathrm{s}^2"
        );
        assert!(format_unit("\\degree").1);
    }
}
