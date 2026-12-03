//! Reading strings, numbers, dimensions, glue, registers and values from the tokens.
//! Ported from ui/kernel/src/kernel/core/parser.ts (matchKeyword ... scanGlueOrDimen).

use super::{is_literal, Parser};
use crate::parse::js::{len16, parse_float, parse_int};
use crate::parse::tokenizer::ends_with_plain_command;
use crate::parse::types::{Dimension, Glue, LatexValue, NumberBase, ValueKind};

/// A number read by scanNumber.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScannedNumber {
    pub number: f64,
    pub base: NumberBase,
}

impl ScannedNumber {
    pub fn to_value(self) -> LatexValue {
        LatexValue::new(ValueKind::Number {
            number: self.number,
            base: Some(self.base),
        })
    }
}

#[derive(Clone, Copy)]
enum Digits {
    Decimal,
    Octal,
    UpperHex,
    AnyHex,
}

impl Digits {
    /// `pattern.test(token)` (unanchored). At the end the original tests "undefined"; the hex pattern of
    /// `x3a` would then loop forever, so the end never matches here.
    fn test(self, token: Option<&str>) -> bool {
        let Some(t) = token else { return false };
        t.chars().any(|c| match self {
            Digits::Decimal => c.is_ascii_digit(),
            Digits::Octal => ('0'..='7').contains(&c),
            Digits::UpperHex => c.is_ascii_digit() || ('A'..='F').contains(&c),
            Digits::AnyHex => c.is_ascii_hexdigit(),
        })
    }
}

impl Parser {
    /// A keyword (case-insensitive), e.g. `pt`, `plus`; the index unchanged if it is not next.
    pub fn match_keyword(&mut self, keyword: &str) -> bool {
        let saved = self.index;
        let mut done = self.end();
        let mut value = String::new();
        while !done {
            let token = self.get();
            if is_literal(Some(&token)) {
                value += &token;
                done = self.end() || len16(&value) >= len16(keyword);
            } else {
                done = true;
            }
        }
        let has = keyword.to_uppercase() == value.to_uppercase();
        if !has {
            self.index = saved;
        }
        has
    }

    /// Literal tokens as a string, up to a `]` or a non-literal token.
    pub fn scan_string(&mut self) -> String {
        let mut result = String::new();
        while !self.end() {
            let token = self.peek_owned().unwrap_or_default();
            if token == "]" {
                return result;
            }
            if token == "<space>" {
                result.push(' ');
            } else if let Some(name) = token.strip_prefix('\\') {
                self.on_error("unexpected-command-in-string", None);
                result += name;
            } else if is_literal(Some(&token)) {
                result += &token;
            } else {
                return result;
            }
            self.next();
        }
        result
    }

    /// The tokens up to a balanced closing `}` as a string (used by \ce).
    pub fn scan_balanced_string(&mut self) -> String {
        let mut result = String::new();
        let mut done = self.end();
        let mut level = 1;
        while !done {
            let token = self.get();
            match token.as_str() {
                "<space>" => result.push(' '),
                "<{>" => {
                    result.push('{');
                    level += 1;
                }
                "<}>" => {
                    level -= 1;
                    if level > 0 {
                        result.push('}');
                    } else {
                        self.index -= 1;
                    }
                }
                "<$>" => result.push('$'),
                "<$$>" => result.push_str("$$"),
                _ => result += &token,
            }
            done = level == 0 || self.end();
        }
        result
    }

    /// The tokens of a brace group as LaTeX, without the braces; '' (nothing read) if no group follows.
    pub fn scan_literal_group(&mut self) -> String {
        if !self.match_token("<{>") {
            return String::new();
        }
        let mut result = String::new();
        let mut level = 1;
        while level > 0 && !self.end() {
            let token = self.get();
            if token == "<}>" {
                level -= 1;
                if level > 0 {
                    result.push('}');
                }
            } else if token == "<{>" {
                level += 1;
                result.push('{');
            } else {
                if ends_with_plain_command(&result)
                    && token
                        .bytes()
                        .next()
                        .is_some_and(|b| b.is_ascii_alphabetic())
                {
                    result.push(' ');
                }
                result += match token.as_str() {
                    "<space>" => " ",
                    "<$$>" => "$$",
                    "<$>" => "$",
                    t => t,
                };
            }
        }
        result
    }

    /// A number: signs, then decimal, octal ('), hexadecimal (" or x) or alphabetic (`) (TeX's scan_int).
    pub fn scan_number(&mut self, is_integer: bool) -> Option<ScannedNumber> {
        let mut negative = false;
        let mut token = self.peek_owned();
        while matches!(token.as_deref(), Some("<space>") | Some("+") | Some("-")) {
            self.get();
            if token.as_deref() == Some("-") {
                negative = !negative;
            }
            token = self.peek_owned();
        }
        let mut is_integer = is_integer;
        let mut radix = 10;
        let mut digits = Digits::Decimal;
        if self.match_token("'") {
            radix = 8;
            digits = Digits::Octal;
            is_integer = true;
        } else if self.match_token("\"") {
            radix = 16;
            digits = Digits::UpperHex;
            is_integer = true;
        } else if self.match_token("x") {
            radix = 16;
            digits = Digits::AnyHex;
            is_integer = true;
        } else if self.match_token("`") {
            let token = self.get();
            if token.is_empty() {
                return None;
            }
            let sign = if negative { -1.0 } else { 1.0 };
            let chars: Vec<char> = token.chars().collect();
            let code = if len16(&token) == 2 && token.starts_with('\\') {
                chars.get(1)
            } else {
                chars.first()
            };
            return Some(ScannedNumber {
                number: sign * code.map_or(0.0, |c| *c as u32 as f64),
                base: NumberBase::Alpha,
            });
        }
        let mut value = String::new();
        while digits.test(self.peek()) {
            value += &self.get();
        }
        if !is_integer && (self.match_token(".") || self.match_token(",")) {
            value.push('.');
            while digits.test(self.peek()) {
                value += &self.get();
            }
        }
        let result = if is_integer {
            parse_int(&value, radix)
        } else {
            parse_float(&value)
        };
        if result.is_nan() {
            return None;
        }
        Some(ScannedNumber {
            number: if negative { -result } else { result },
            base: match radix {
                16 => NumberBase::Hexadecimal,
                8 => NumberBase::Octal,
                _ => NumberBase::Decimal,
            },
        })
    }

    /// A register reference, with a factor (`2\thinmuskip`, `-\jot`, `\global\foo`), or None (index unchanged).
    pub fn scan_register(&mut self) -> Option<LatexValue> {
        let index = self.index;
        let number = self.scan_number(false);
        self.skip_whitespace();
        if self.match_token("\\relax") {
            return number.map(ScannedNumber::to_value);
        }
        let mut negative = false;
        if number.is_none() {
            loop {
                match self.peek() {
                    Some("-") => negative = !negative,
                    Some("+") => {}
                    _ => break,
                }
                self.next();
                self.skip_whitespace();
            }
        }
        let reg = |register: String, factor: Option<f64>, global: Option<bool>| {
            LatexValue::new(ValueKind::Register {
                register,
                factor,
                global,
            })
        };
        if self.match_token("\\global") {
            self.skip_whitespace();
            let register = self.get();
            if register.starts_with('\\') {
                if let Some(n) = number {
                    return Some(reg(
                        register,
                        Some(if negative { -n.number } else { n.number }),
                        Some(true),
                    ));
                }
                if negative {
                    return Some(reg(register, Some(-1.0), Some(true)));
                }
                return Some(reg(register, None, Some(true)));
            }
            self.index = index;
            return None;
        }
        let register = self.get();
        if !register.starts_with('\\') {
            self.index = index;
            return None;
        }
        let register = register[1..].to_string();
        if !self.context.has_register(&register) {
            self.index = index;
            return None;
        }
        if !negative || number.is_some() {
            let n = number.map_or(1.0, |n| n.number);
            return Some(reg(register, Some(if negative { -n } else { n }), None));
        }
        Some(reg(register, None, None))
    }

    /// A value: a register, glue or dimension with a unit, a number, or a string.
    pub fn scan_value(&mut self) -> Option<LatexValue> {
        if let Some(r) = self.scan_register() {
            return Some(r);
        }
        let index = self.index;
        if let Some(glue) = self.scan_glue_or_dimen() {
            let has_unit = match &glue.kind {
                ValueKind::Dimension(d) => d.unit.is_some(),
                ValueKind::Glue(g) => g.glue.unit.is_some(),
                _ => false,
            };
            if has_unit {
                return Some(glue);
            }
        }
        self.index = index;
        if let Some(n) = self.scan_number(true) {
            return Some(n.to_value());
        }
        // a sign scanNumber read belongs to a string (xcolor's complement, `\color{-red}`)
        let mut sign = index;
        while sign < self.index && self.tokens[sign] == "<space>" {
            sign += 1;
        }
        if sign < self.index && (self.tokens[sign] == "-" || self.tokens[sign] == "+") {
            self.index = sign;
        }
        if self.end() || !is_literal(self.peek()) {
            return None;
        }
        let s = self.scan_string();
        if !s.is_empty() {
            return Some(LatexValue::string(&s));
        }
        None
    }

    /// A dimension: a number and an optional unit (TeX's scan_dimen).
    pub fn scan_dimen(&mut self) -> Option<Dimension> {
        let value = self.scan_number(false)?;
        let dimension = value.number;
        self.skip_whitespace();
        self.match_keyword("true");
        self.skip_whitespace();
        let unit = [
            "pt", "mm", "cm", "ex", "px", "em", "bp", "dd", "pc", "in", "mu",
        ]
        .into_iter()
        .find(|u| self.match_keyword(u));
        Some(Dimension::new(dimension, unit))
    }

    /// Glue (`1em plus 2pt minus 1pt`) or a dimension.
    pub fn scan_glue_or_dimen(&mut self) -> Option<LatexValue> {
        let dimen = self.scan_dimen()?;
        self.skip_whitespace();
        if self.match_token("\\relax") {
            return Some(LatexValue::dimension(dimen));
        }
        let mut result = Glue {
            glue: dimen.clone(),
            grow: None,
            shrink: None,
        };
        let glue = |g: Glue| LatexValue::new(ValueKind::Glue(g));
        if self.match_keyword("plus") {
            match self.scan_dimen() {
                Some(grow) => result.grow = Some(grow),
                None => return Some(glue(result)),
            }
        }
        self.skip_whitespace();
        if self.match_token("\\relax") {
            return Some(glue(result));
        }
        self.skip_whitespace();
        if self.match_keyword("minus") {
            match self.scan_dimen() {
                Some(shrink) => result.shrink = Some(shrink),
                None => return Some(glue(result)),
            }
        }
        if result.grow.is_none() && result.shrink.is_none() {
            return Some(LatexValue::dimension(dimen));
        }
        Some(glue(result))
    }
}
