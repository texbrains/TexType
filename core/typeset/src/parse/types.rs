//! The value types of the formula model: modes, atom types, branches, styles, LaTeX values and command arguments.
//! Ported from ui/kernel/src/kernel/core/types.ts, public/core-types.ts and latex-commands/types.ts.

use serde_json::{Map, Value};

use super::js::num;

/// The parse mode of a run of LaTeX.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParseMode {
    Math,
    Text,
    Latex,
}

impl ParseMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ParseMode::Math => "math",
            ParseMode::Text => "text",
            ParseMode::Latex => "latex",
        }
    }
    pub fn parse(s: &str) -> Option<ParseMode> {
        match s {
            "math" => Some(ParseMode::Math),
            "text" => Some(ParseMode::Text),
            "latex" => Some(ParseMode::Latex),
            _ => None,
        }
    }
}

/// TeX's four math styles, by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathstyleName {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl MathstyleName {
    pub fn as_str(self) -> &'static str {
        match self {
            MathstyleName::Display => "displaystyle",
            MathstyleName::Text => "textstyle",
            MathstyleName::Script => "scriptstyle",
            MathstyleName::ScriptScript => "scriptscriptstyle",
        }
    }
    pub fn parse(s: &str) -> Option<MathstyleName> {
        match s {
            "displaystyle" => Some(MathstyleName::Display),
            "textstyle" => Some(MathstyleName::Text),
            "scriptstyle" => Some(MathstyleName::Script),
            "scriptscriptstyle" => Some(MathstyleName::ScriptScript),
            _ => None,
        }
    }
}

macro_rules! atom_types {
    ($($variant:ident => $name:literal),* $(,)?) => {
        /// The type of an atom (core/types.ts AtomType).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum AtomType { $($variant),* }
        impl AtomType {
            pub fn as_str(self) -> &'static str {
                match self { $(AtomType::$variant => $name),* }
            }
            pub fn parse(s: &str) -> Option<AtomType> {
                match s { $($name => Some(AtomType::$variant),)* _ => None }
            }
        }
    };
}

atom_types! {
    Accent => "accent", Array => "array", Box => "box", Chem => "chem", Choice => "choice",
    Composition => "composition", Delim => "delim", Enclose => "enclose", ExtensibleSymbol => "extensible-symbol",
    Error => "error", First => "first", Genfrac => "genfrac", Group => "group", Latex => "latex",
    LatexGroup => "latexgroup", LeftRight => "leftright", Line => "line", Macro => "macro",
    MacroArgument => "macro-argument", Subsup => "subsup", Operator => "operator", Overlap => "overlap",
    Overunder => "overunder", Placeholder => "placeholder", Phantom => "phantom", Root => "root", Rule => "rule",
    SizedDelim => "sizeddelim", Space => "space", Spacing => "spacing", Surd => "surd", Text => "text",
    Tooltip => "tooltip", Prompt => "prompt", Mbin => "mbin", Mclose => "mclose", Minner => "minner", Mop => "mop",
    Mopen => "mopen", Mord => "mord", Mpunct => "mpunct", Mrel => "mrel",
}

/// TeX's box types (core/types.ts BoxType), the inter-atom spacing class.
pub type BoxType = &'static str;

/// The named branches of an atom, in the order of NAMED_BRANCHES.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BranchName {
    Body,
    Above,
    Below,
    Superscript,
    Subscript,
}

impl BranchName {
    pub const ALL: [BranchName; 5] = [
        BranchName::Body,
        BranchName::Above,
        BranchName::Below,
        BranchName::Superscript,
        BranchName::Subscript,
    ];
    /// The keyboard order (KERNEL_NAVIGATION_BRANCHES).
    pub const NAVIGATION: [BranchName; 5] = [
        BranchName::Body,
        BranchName::Above,
        BranchName::Below,
        BranchName::Subscript,
        BranchName::Superscript,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            BranchName::Body => "body",
            BranchName::Above => "above",
            BranchName::Below => "below",
            BranchName::Superscript => "superscript",
            BranchName::Subscript => "subscript",
        }
    }
}

/// Where an atom is in its parent: a named branch or an array cell (row, column).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    Named(BranchName),
    Cell(usize, usize),
}

/// How the limits of an operator are placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limits {
    Auto,
    OverUnder,
    Adjacent,
}

impl Limits {
    pub fn as_str(self) -> &'static str {
        match self {
            Limits::Auto => "auto",
            Limits::OverUnder => "over-under",
            Limits::Adjacent => "adjacent",
        }
    }
    pub fn parse(s: &str) -> Option<Limits> {
        match s {
            "auto" => Some(Limits::Auto),
            "over-under" => Some(Limits::OverUnder),
            "adjacent" => Some(Limits::Adjacent),
            _ => None,
        }
    }
}

/// A style property value. `Undefined` is a key present with the value `undefined` (JavaScript): it counts as a
/// key (a `style` object is written) but is not written itself.
#[derive(Clone, Debug, PartialEq)]
pub enum SVal {
    Str(String),
    Num(f64),
    Undefined,
    /// `null` (a color that is not a string): written as null
    Null,
}

impl SVal {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            SVal::Str(s) => Some(s),
            _ => None,
        }
    }
    /// JavaScript truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            SVal::Str(s) => !s.is_empty(),
            SVal::Num(n) => *n != 0.0 && !n.is_nan(),
            SVal::Undefined | SVal::Null => false,
        }
    }
    pub fn to_json(&self) -> Option<Value> {
        match self {
            SVal::Str(s) => Some(Value::String(s.clone())),
            SVal::Num(n) => Some(num(*n)),
            SVal::Undefined => None,
            SVal::Null => Some(Value::Null),
        }
    }
}

/// A style (core/types.ts PrivateStyle): an object of properties in insertion order (color, backgroundColor,
/// fontSize, variant, variantStyle, fontFamily, fontShape, fontSeries, verbatimColor, verbatimBackgroundColor...).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    entries: Vec<(String, SVal)>,
}

impl Style {
    pub fn new() -> Style {
        Style::default()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn entries(&self) -> &[(String, SVal)] {
        &self.entries
    }
    /// The property, absent or not (`undefined` included).
    pub fn get(&self, key: &str) -> Option<&SVal> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
    /// A string property; None if absent, undefined or not a string.
    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(|v| v.as_str())
    }
    /// JavaScript truthiness of `style[key]`.
    pub fn truthy(&self, key: &str) -> bool {
        self.get(key).is_some_and(|v| v.truthy())
    }
    pub fn set(&mut self, key: &str, value: SVal) {
        if let Some(entry) = self.entries.iter_mut().find(|(k, _)| k == key) {
            entry.1 = value;
        } else {
            self.entries.push((key.to_string(), value));
        }
    }
    pub fn set_str(&mut self, key: &str, value: &str) {
        self.set(key, SVal::Str(value.to_string()));
    }
    pub fn remove(&mut self, key: &str) {
        self.entries.retain(|(k, _)| k != key);
    }
    /// `{ ...self, ...other }`
    pub fn merged(&self, other: &Style) -> Style {
        let mut result = self.clone();
        for (k, v) in &other.entries {
            result.set(k, v.clone());
        }
        result
    }
    pub fn with(mut self, key: &str, value: &str) -> Style {
        self.set_str(key, value);
        self
    }
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        for (k, v) in &self.entries {
            if let Some(v) = v.to_json() {
                map.insert(k.clone(), v);
            }
        }
        Value::Object(map)
    }
}

/// A dimension: a number and a unit (`pt` if none).
#[derive(Clone, Debug, PartialEq)]
pub struct Dimension {
    pub dimension: f64,
    pub unit: Option<String>,
}

impl Dimension {
    pub fn new(dimension: f64, unit: Option<&str>) -> Dimension {
        Dimension {
            dimension,
            unit: unit.map(str::to_string),
        }
    }
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("dimension".into(), num(self.dimension));
        if let Some(u) = &self.unit {
            map.insert("unit".into(), Value::String(u.clone()));
        }
        Value::Object(map)
    }
}

/// Glue: a dimension that may grow and shrink.
#[derive(Clone, Debug, PartialEq)]
pub struct Glue {
    pub glue: Dimension,
    pub grow: Option<Dimension>,
    pub shrink: Option<Dimension>,
}

/// The base a number was written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberBase {
    Decimal,
    Octal,
    Hexadecimal,
    Alpha,
}

impl NumberBase {
    pub fn as_str(self) -> &'static str {
        match self {
            NumberBase::Decimal => "decimal",
            NumberBase::Octal => "octal",
            NumberBase::Hexadecimal => "hexadecimal",
            NumberBase::Alpha => "alpha",
        }
    }
}

/// What a LaTeX value is (core-types.ts LatexValue without `relax`).
#[derive(Clone, Debug, PartialEq)]
pub enum ValueKind {
    Dimension(Dimension),
    Glue(Glue),
    Number {
        number: f64,
        base: Option<NumberBase>,
    },
    Register {
        register: String,
        factor: Option<f64>,
        global: Option<bool>,
    },
    String(String),
}

/// A LaTeX value: a dimension, glue, number, register reference or string.
#[derive(Clone, Debug, PartialEq)]
pub struct LatexValue {
    pub kind: ValueKind,
    pub relax: Option<bool>,
}

impl LatexValue {
    pub fn new(kind: ValueKind) -> LatexValue {
        LatexValue { kind, relax: None }
    }
    pub fn dimension(d: Dimension) -> LatexValue {
        LatexValue::new(ValueKind::Dimension(d))
    }
    pub fn string(s: &str) -> LatexValue {
        LatexValue::new(ValueKind::String(s.to_string()))
    }
    pub fn number(n: f64) -> LatexValue {
        LatexValue::new(ValueKind::Number {
            number: n,
            base: None,
        })
    }
    pub fn as_string(&self) -> Option<&str> {
        match &self.kind {
            ValueKind::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        match &self.kind {
            ValueKind::Dimension(d) => return with_relax(d.to_json(), self.relax),
            ValueKind::Glue(g) => {
                map.insert("glue".into(), g.glue.to_json());
                if let Some(s) = &g.shrink {
                    map.insert("shrink".into(), s.to_json());
                }
                if let Some(s) = &g.grow {
                    map.insert("grow".into(), s.to_json());
                }
            }
            ValueKind::Number { number, base } => {
                map.insert("number".into(), num(*number));
                if let Some(b) = base {
                    map.insert("base".into(), Value::String(b.as_str().into()));
                }
            }
            ValueKind::Register {
                register,
                factor,
                global,
            } => {
                map.insert("register".into(), Value::String(register.clone()));
                if let Some(g) = global {
                    map.insert("global".into(), Value::Bool(*g));
                }
                if let Some(f) = factor {
                    map.insert("factor".into(), num(*f));
                }
            }
            ValueKind::String(s) => {
                map.insert("string".into(), Value::String(s.clone()));
            }
        }
        with_relax(Value::Object(map), self.relax)
    }
}

fn with_relax(mut v: Value, relax: Option<bool>) -> Value {
    if let (Some(r), Value::Object(map)) = (relax, &mut v) {
        map.insert("relax".into(), Value::Bool(r));
    }
    v
}

/// The argument of \bbox: background color, padding, border.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BBoxParameter {
    pub backgroundcolor: Option<LatexValue>,
    pub padding: Option<LatexValue>,
    pub border: Option<String>,
}

impl BBoxParameter {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        if let Some(v) = &self.padding {
            map.insert("padding".into(), v.to_json());
        }
        if let Some(v) = &self.border {
            map.insert("border".into(), Value::String(v.clone()));
        }
        if let Some(v) = &self.backgroundcolor {
            map.insert("backgroundcolor".into(), v.to_json());
        }
        Value::Object(map)
    }
}

/// A column of an array's column specification.
#[derive(Clone, Debug, PartialEq)]
pub enum ColumnFormat {
    /// a content column: 'l', 'c', 'r' or 'm' (multline)
    Align(String),
    /// a gap between columns: a width, or atoms set between the columns (`@{...}`, `!{...}`)
    Gap(GapValue),
    /// a rule between columns: 'solid' or 'dashed'
    Separator(String),
}

/// The content of a column gap.
#[derive(Clone, Debug, PartialEq)]
pub enum GapValue {
    Width(f64),
    Atoms(Vec<super::atom::AtomId>),
}

/// A column specification as read (scanColspec): the columns and the specification as written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColSpec {
    pub columns: Vec<ColumnFormat>,
    pub source: Option<String>,
}

/// An argument of a command (latex-commands/types.ts Argument).
#[derive(Clone, Debug, PartialEq)]
pub enum Argument {
    String(String),
    Value(LatexValue),
    BBox(BBoxParameter),
    ColSpec(ColSpec),
    /// `{ group: atoms }`
    Group(Vec<super::atom::AtomId>),
    /// a list of atoms
    Atoms(Vec<super::atom::AtomId>),
}

impl Argument {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Argument::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_value(&self) -> Option<&LatexValue> {
        match self {
            Argument::Value(v) => Some(v),
            _ => None,
        }
    }
}

/// The arguments of a command: `None` is an optional argument not given (`null`).
pub type Args = Vec<Option<Argument>>;

/// A parameter of a command or environment: its type and whether it is optional.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub is_optional: bool,
    /// 'math', 'text', 'auto', 'bbox', 'colspec', 'delim', 'value', 'rest', 'string', 'balanced-string',
    /// 'expression', or a mode with a trailing '*' (an argument read after the command)
    pub kind: String,
}

/// A syntax error met while parsing.
#[derive(Clone, Debug, PartialEq)]
pub struct LatexSyntaxError {
    pub code: String,
    pub arg: Option<String>,
    pub latex: Option<String>,
    pub before: String,
    pub after: String,
}

/// A macro definition (core-types.ts MacroDefinition).
#[derive(Clone, Debug, PartialEq)]
pub struct MacroDefinition {
    pub def: String,
    pub args: Option<usize>,
    pub capture_selection: Option<bool>,
    pub expand: Option<bool>,
    pub def_without_last_argument: Option<String>,
    /// read as if its body stood in its place (`commands::Defined::inline`)
    pub inline: bool,
}

/// A register value: a number, a string or a LaTeX value.
#[derive(Clone, Debug, PartialEq)]
pub enum RegisterValue {
    Number(f64),
    String(String),
    Value(LatexValue),
}

impl RegisterValue {
    /// JavaScript truthiness (an object is always true).
    pub fn truthy(&self) -> bool {
        match self {
            RegisterValue::Number(n) => *n != 0.0 && !n.is_nan(),
            RegisterValue::String(s) => !s.is_empty(),
            RegisterValue::Value(_) => true,
        }
    }
}
