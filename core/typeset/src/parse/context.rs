//! The parsing context: registers, macros, the letter shape style and the color maps; and the evaluation of
//! LaTeX values against the registers. Ported from ui/kernel/src/kernel/core/context.ts and context-utils.ts.

use std::cell::RefCell;
use std::rc::Rc;

use super::color::{default_background_color_map, default_color_map};
use super::js::{number_to_string, parse_float, to_number};
use super::macros::{default_macro, MacroDictionary};
use super::registers::{convert_dimension_to_pt, default_registers, Registers, PT_PER_EM};
use super::types::{
    Dimension, Glue, LatexValue, MacroDefinition, MathstyleName, RegisterValue, Style, ValueKind,
};

/// The context of a parse (core/context.ts Context). Clones share the registers, as the original's contexts
/// made from one another do.
#[derive(Clone, Debug)]
pub struct Context {
    pub registers: Rc<RefCell<Registers>>,
    pub smart_fence: bool,
    /// 'tex', 'french', 'iso' or 'upright'
    pub letter_shape_style: String,
    pub min_font_scale: f64,
    pub max_matrix_cols: usize,
    pub placeholder_symbol: String,
    /// the user's macros, which replace the defined commands of the table (None: the table's)
    pub macros: Option<Rc<MacroDictionary>>,
    pub mathstyle: MathstyleName,
    pub color: String,
    pub background_color: String,
}

impl Default for Context {
    fn default() -> Self {
        Context::default_context()
    }
}

impl Context {
    /// getDefaultContext()
    pub fn default_context() -> Context {
        Context {
            registers: Rc::new(RefCell::new(default_registers())),
            smart_fence: false,
            letter_shape_style: "tex".into(),
            min_font_scale: 0.0,
            max_matrix_cols: 10,
            placeholder_symbol: "\u{25a2}".into(),
            macros: None,
            mathstyle: MathstyleName::Display,
            color: String::new(),
            background_color: String::new(),
        }
    }

    /// `new Context({ from, mathstyle }, style)`: the same registers and macros, the given math style, the
    /// style's colors.
    pub fn derive(&self, mathstyle: Option<MathstyleName>, style: Option<&Style>) -> Context {
        let mut c = self.clone();
        if let Some(m) = mathstyle {
            c.mathstyle = m;
        } else {
            c.mathstyle = MathstyleName::Display;
        }
        c.color = style
            .and_then(|s| s.str("color"))
            .filter(|c| !c.is_empty() && *c != "none")
            .unwrap_or("")
            .into();
        c.background_color = style
            .and_then(|s| s.str("backgroundColor"))
            .filter(|c| !c.is_empty() && *c != "none")
            .unwrap_or("")
            .into();
        c
    }

    /// getMacro: the user's macro of the name, or (with no user macros) the table's defined command.
    pub fn get_macro(&self, token: &str) -> Option<MacroDefinition> {
        let name = token.strip_prefix('\\')?;
        match &self.macros {
            Some(user) => user.get(name).cloned(),
            None => default_macro(name),
        }
    }

    /// True if the register exists and its value is truthy (`if (this.context.registers[name])`).
    pub fn has_register(&self, name: &str) -> bool {
        self.registers
            .borrow()
            .get(name)
            .is_some_and(RegisterValue::truthy)
    }

    pub fn get_register(&self, name: &str) -> Option<RegisterValue> {
        self.registers.borrow().get(name).cloned()
    }

    pub fn set_register(&self, name: &str, value: Option<RegisterValue>) {
        let mut r = self.registers.borrow_mut();
        match value {
            Some(v) => {
                r.insert(name.to_string(), v);
            }
            None => {
                r.remove(name);
            }
        }
    }

    /// The value of a register reference (Context.evaluate); other values unchanged.
    pub fn evaluate(&self, value: &LatexValue) -> Option<LatexValue> {
        let ValueKind::Register {
            register, factor, ..
        } = &value.kind
        else {
            return Some(value.clone());
        };
        let factor = match factor {
            Some(f) if *f != 1.0 => *f,
            _ => 1.0,
        };
        let val = self.get_register(register)?;
        match val {
            RegisterValue::String(s) => Some(LatexValue::string(&format!(
                "{}{}",
                number_to_string(to_number(&s)),
                s
            ))),
            RegisterValue::Number(n) => Some(LatexValue::number(factor * n)),
            RegisterValue::Value(v) => {
                let result = self.evaluate(&v)?;
                Some(match result.kind {
                    // (the original concatenates Number(object): NaN)
                    ValueKind::String(s) => LatexValue::string(&format!("NaN{s}")),
                    ValueKind::Number { number, .. } => LatexValue::number(factor * number),
                    ValueKind::Dimension(d) => LatexValue {
                        kind: ValueKind::Dimension(Dimension {
                            dimension: factor * d.dimension,
                            unit: d.unit,
                        }),
                        relax: result.relax,
                    },
                    ValueKind::Glue(g) => {
                        let m = |d: Dimension| Dimension {
                            dimension: factor * d.dimension,
                            unit: d.unit,
                        };
                        LatexValue {
                            kind: ValueKind::Glue(Glue {
                                glue: m(g.glue),
                                grow: g.grow.map(m),
                                shrink: g.shrink.map(m),
                            }),
                            relax: result.relax,
                        }
                    }
                    ValueKind::Register { .. } => value.clone(),
                })
            }
        }
    }

    /// A value as a dimension (Context.toDimension).
    pub fn to_dimension(&self, value: &LatexValue) -> Option<Dimension> {
        let val = self.evaluate(value)?;
        match val.kind {
            ValueKind::Dimension(d) => Some(d),
            ValueKind::Glue(g) => Some(g.glue),
            ValueKind::Number { number, .. } => Some(Dimension::new(number, None)),
            ValueKind::String(s) => {
                let number = parse_float(&s);
                let unit = ["mm", "cm", "ex", "px", "em", "bp", "dd", "pc", "in", "mu"]
                    .into_iter()
                    .find(|u| s.ends_with(u));
                Some(Dimension::new(number, unit))
            }
            ValueKind::Register { .. } => None,
        }
    }

    /// A value in ems (Context.toEm).
    pub fn to_em(&self, value: Option<&LatexValue>, precision: Option<i32>) -> f64 {
        let Some(value) = value else { return 0.0 };
        match self.to_dimension(value) {
            Some(d) => convert_dimension_to_pt(Some(&d), precision) / PT_PER_EM,
            None => 0.0,
        }
    }

    /// A value as a number (Context.toNumber).
    pub fn to_number(&self, value: Option<&LatexValue>) -> Option<f64> {
        let val = self.evaluate(value?)?;
        match val.kind {
            ValueKind::Number { number, .. } => Some(number),
            ValueKind::Dimension(d) => Some(d.dimension),
            ValueKind::Glue(g) => Some(g.glue.dimension),
            ValueKind::String(s) => Some(to_number(&s)),
            ValueKind::Register { .. } => None,
        }
    }

    /// A value as a CSS color (Context.toColor).
    pub fn to_color(&self, value: Option<&LatexValue>) -> Option<String> {
        let val = self.evaluate(value?)?;
        match val.kind {
            ValueKind::String(s) => Some(default_color_map(&s).unwrap_or(s)),
            _ => None,
        }
    }

    /// A value as a CSS background color (Context.toBackgroundColor).
    pub fn to_background_color(&self, value: Option<&LatexValue>) -> Option<String> {
        let val = self.evaluate(value?)?;
        match val.kind {
            ValueKind::String(s) => Some(default_background_color_map(&s).unwrap_or(s)),
            _ => None,
        }
    }
}
