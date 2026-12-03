//! TeX's registers with their default values, and LaTeX values as dimensions and as LaTeX.
//! Ported from ui/kernel/src/kernel/core/registers.ts and registers-utils.ts.

use std::collections::HashMap;

use super::js::{int_to_radix, number_to_string, round};
use super::types::{Dimension, Glue, LatexValue, NumberBase, RegisterValue, ValueKind};

/// Registers by name (without the backslash).
pub type Registers = HashMap<String, RegisterValue>;

/// Points per em (font-metrics.ts PT_PER_EM).
pub const PT_PER_EM: f64 = 10.0;

fn dim(d: f64) -> RegisterValue {
    RegisterValue::Value(LatexValue::dimension(Dimension::new(d, None)))
}

fn dim_unit(d: f64, unit: &str) -> RegisterValue {
    RegisterValue::Value(LatexValue::dimension(Dimension::new(d, Some(unit))))
}

fn glue(
    g: (f64, Option<&str>),
    grow: Option<(f64, Option<&str>)>,
    shrink: Option<(f64, Option<&str>)>,
) -> RegisterValue {
    RegisterValue::Value(LatexValue::new(ValueKind::Glue(Glue {
        glue: Dimension::new(g.0, g.1),
        grow: grow.map(|(d, u)| Dimension::new(d, u)),
        shrink: shrink.map(|(d, u)| Dimension::new(d, u)),
    })))
}

fn reg(name: &str) -> RegisterValue {
    RegisterValue::Value(LatexValue::new(ValueKind::Register {
        register: name.into(),
        factor: None,
        global: None,
    }))
}

/// The registers every parse starts with (registers.ts DEFAULT_REGISTERS). The date registers are left out: no
/// formula's parse depends on their values.
pub fn default_registers() -> Registers {
    let pt = None;
    let mu = Some("mu");
    let mut r: Registers = HashMap::new();
    let mut set = |k: &str, v: RegisterValue| {
        r.insert(k.to_string(), v);
    };
    set("p@", dim(1.0));
    set("z@", dim(0.0));
    set("maxdimen", dim(16383.99999));
    set("hfuzz", dim(0.1));
    set("vfuzz", dim(0.1));
    set("overfullrule", dim(5.0));
    set("hsize", dim_unit(6.5, "in"));
    set("vsize", dim_unit(8.9, "in"));
    set("parindent", dim(20.0));
    set("maxdepth", dim(4.0));
    set("splitmaxdepth", reg("maxdimen"));
    set("boxmaxdepth", reg("maxdimen"));
    set("delimitershortfall", dim(5.0));
    set("nulldelimiterspace", dim_unit(1.2, "pt"));
    set("scriptspace", dim(0.5));
    set("topskip", dim(10.0));
    set("splittopskip", dim(10.0));
    set("normalbaselineskip", dim(12.0));
    set("normallineskip", dim(1.0));
    set("normallineskiplimit", dim(0.0));
    set("jot", dim(3.0));
    set("doublerulesep", dim(2.0));
    set("arrayrulewidth", dim(0.4));
    set("arraycolsep", dim(5.0));
    set("fboxsep", dim(3.0));
    set("fboxrule", dim(0.4));
    set("z@skip", glue((0.0, pt), Some((0.0, pt)), Some((0.0, pt))));
    set(
        "hideskip",
        glue((-1000.0, pt), Some((1.0, Some("fill"))), None),
    );
    set(
        "@flushglue",
        glue((0.0, pt), Some((1.0, Some("fill"))), None),
    );
    set("parskip", glue((0.0, pt), Some((1.0, pt)), None));
    set(
        "abovedisplayskip",
        glue((12.0, pt), Some((3.0, pt)), Some((9.0, pt))),
    );
    set(
        "abovedisplayshortskip",
        glue((0.0, pt), Some((3.0, pt)), None),
    );
    set(
        "belowdisplayskip",
        glue((12.0, pt), Some((3.0, pt)), Some((9.0, pt))),
    );
    set(
        "belowdisplayshortskip",
        glue((7.0, pt), Some((3.0, pt)), Some((4.0, pt))),
    );
    set(
        "parfillskip",
        glue((0.0, pt), Some((1.0, Some("fil"))), None),
    );
    set("thinmuskip", glue((3.0, mu), None, None));
    set(
        "medmuskip",
        glue((4.0, mu), Some((2.0, mu)), Some((4.0, mu))),
    );
    set("thickmuskip", glue((5.0, mu), Some((5.0, mu)), None));
    set(
        "smallskipamount",
        glue((3.0, pt), Some((1.0, pt)), Some((1.0, pt))),
    );
    set(
        "medskipamount",
        glue((6.0, pt), Some((2.0, pt)), Some((3.0, pt))),
    );
    set(
        "bigskipamount",
        glue((12.0, pt), Some((2.0, pt)), Some((4.0, pt))),
    );
    for (k, v) in [
        ("pretolerance", 100.0),
        ("tolerance", 200.0),
        ("hbadness", 1000.0),
        ("vbadness", 1000.0),
        ("linepenalty", 10.0),
        ("hyphenpenalty", 50.0),
        ("exhyphenpenalty", 50.0),
        ("binoppenalty", 700.0),
        ("relpenalty", 500.0),
        ("clubpenalty", 150.0),
        ("widowpenalty", 150.0),
        ("displaywidowpenalty", 50.0),
        ("brokenpenalty", 100.0),
        ("predisplaypenalty", 10000.0),
        ("doublehyphendemerits", 10000.0),
        ("finalhyphendemerits", 5000.0),
        ("adjdemerits", 10000.0),
        ("tracinglostchars", 1.0),
        ("uchyph", 1.0),
        ("delimiterfactor", 901.0),
        ("defaultskewchar", -1.0),
        ("newlinechar", -1.0),
        ("showboxbreadth", 5.0),
        ("showboxdepth", 3.0),
        ("errorcontextlines", 5.0),
        ("interdisplaylinepenalty", 100.0),
        ("interfootnotelinepenalty", 100.0),
        ("baselineSkip", 1.2),
        ("arraystretch", 1.0),
        ("month", 1.0),
        ("day", 1.0),
        ("year", 2026.0),
    ] {
        set(k, RegisterValue::Number(v));
    }
    set("defaulthyphenchar", RegisterValue::String("\\-".into()));
    r
}

fn unit_factor(unit: Option<&str>) -> f64 {
    match unit.unwrap_or("pt") {
        "pt" => 1.0,
        "mm" => 7227.0 / 2540.0,
        "cm" => 7227.0 / 254.0,
        "ex" => 35271.0 / 8192.0,
        "px" => 3.0 / 4.0,
        "em" => PT_PER_EM,
        "bp" => 803.0 / 800.0,
        "dd" => 1238.0 / 1157.0,
        "pc" => 12.0,
        "in" => 72.27,
        "mu" => 10.0 / 18.0,
        _ => f64::NAN,
    }
}

/// A dimension in points (registers-utils.ts convertDimensionToPt).
pub fn convert_dimension_to_pt(value: Option<&Dimension>, precision: Option<i32>) -> f64 {
    let Some(value) = value else { return 0.0 };
    let f = unit_factor(value.unit.as_deref());
    if let Some(p) = precision {
        let factor = 10f64.powi(p);
        return round(value.dimension / PT_PER_EM * f * factor) / factor;
    }
    value.dimension * f
}

/// A dimension in ems.
pub fn convert_dimension_to_em(value: Option<&Dimension>, precision: Option<i32>) -> f64 {
    let result = convert_dimension_to_pt(value, None) / PT_PER_EM;
    if let Some(p) = precision {
        let factor = 10f64.powi(p);
        return round(result * factor) / factor;
    }
    result
}

pub fn serialize_dimension(value: &Dimension) -> String {
    format!(
        "{}{}",
        number_to_string(value.dimension),
        value.unit.as_deref().unwrap_or("pt")
    )
}

pub fn serialize_glue(value: &Glue) -> String {
    let mut result = serialize_dimension(&value.glue);
    if let Some(g) = value.grow.as_ref().filter(|g| g.dimension != 0.0) {
        result += &format!(" plus {}", serialize_dimension(g));
    }
    if let Some(s) = value.shrink.as_ref().filter(|s| s.dimension != 0.0) {
        result += &format!(" minus {}", serialize_dimension(s));
    }
    result
}

/// A LaTeX value as LaTeX (registers-utils.ts serializeLatexValue).
pub fn serialize_latex_value(value: Option<&LatexValue>) -> Option<String> {
    let value = value?;
    let mut result = String::new();
    match &value.kind {
        ValueKind::Dimension(d) => result = serialize_dimension(d),
        ValueKind::Glue(g) => result = serialize_glue(g),
        ValueKind::Number { number, base } => match base {
            None | Some(NumberBase::Decimal) => result = number_to_string(*number),
            Some(NumberBase::Alpha) => {
                result = format!(
                    "`{}",
                    char::from_u32(*number as u32)
                        .map(String::from)
                        .unwrap_or_default()
                )
            }
            Some(b) => {
                let i = (round(*number) as i64 as u32) as u64;
                if *b == NumberBase::Hexadecimal {
                    let mut s = int_to_radix(i, 16).to_uppercase();
                    let width = if i <= 0xff {
                        2
                    } else if i <= 0xffff {
                        4
                    } else if i <= 0xffffff {
                        6
                    } else {
                        8
                    };
                    while s.len() < width {
                        s.insert(0, '0');
                    }
                    result = format!("\"{s}");
                } else {
                    let mut s = int_to_radix(i, 8);
                    let width = if i <= 0o77 {
                        2
                    } else if i <= 0x7777 {
                        4
                    } else {
                        8
                    };
                    while s.len() < width {
                        s.insert(0, '0');
                    }
                    result = format!("'{s}");
                }
            }
        },
        ValueKind::Register {
            register,
            factor,
            global,
        } => {
            if let Some(f) = factor {
                if *f == -1.0 {
                    result = "-".into();
                } else if *f != 1.0 {
                    result = number_to_string(*f);
                }
            }
            if global.unwrap_or(false) {
                result += "\\global";
            }
            result += &format!("\\{register}");
        }
        ValueKind::String(s) => result = s.clone(),
    }
    if value.relax.unwrap_or(false) {
        result += "\\relax";
    }
    Some(result)
}

/// A LaTeX value times a factor (registers-utils.ts multiplyLatexValue).
pub fn multiply_latex_value(value: Option<&LatexValue>, factor: f64) -> Option<LatexValue> {
    let value = value?;
    let kind = match &value.kind {
        ValueKind::Number { number, base } => ValueKind::Number {
            number: number * factor,
            base: *base,
        },
        ValueKind::Register {
            register,
            factor: f,
            global,
        } => ValueKind::Register {
            register: register.clone(),
            factor: Some(match f {
                Some(f) if *f != 0.0 => f * factor,
                _ => factor,
            }),
            global: *global,
        },
        ValueKind::Dimension(d) => ValueKind::Dimension(Dimension {
            dimension: d.dimension * factor,
            unit: d.unit.clone(),
        }),
        ValueKind::Glue(g) => {
            let m = |d: &Dimension| Dimension {
                dimension: d.dimension * factor,
                unit: d.unit.clone(),
            };
            return Some(LatexValue::new(ValueKind::Glue(Glue {
                glue: m(&g.glue),
                grow: g.grow.as_ref().map(m),
                shrink: g.shrink.as_ref().map(m),
            })));
        }
        ValueKind::String(_) => return None,
    };
    Some(LatexValue {
        kind,
        relax: value.relax,
    })
}
