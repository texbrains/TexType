//! The one dictionary behind the input judgment (ui/kernel/src/typing/dictionary.ts): every typed word or symbol
//! sequence that turns into something else, and every fixed name that is set upright.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

// SI prefixes typed as plain letters (micro is \mu and is not a letter run).
const SI_PREFIXES: [&str; 23] = [
    "Q", "R", "Y", "Z", "E", "P", "T", "G", "M", "k", "h", "da", "d", "c", "m", "n", "p", "f", "a",
    "z", "y", "r", "q",
];

// Units that take SI prefixes: base and derived SI units with letter symbols, plus accepted units commonly prefixed.
const PREFIXABLE_UNITS: [&str; 33] = [
    "m", "g", "s", "A", "K", "mol", "cd", "Hz", "N", "Pa", "J", "W", "C", "V", "F", "S", "Wb", "T",
    "H", "lm", "lx", "Bq", "Gy", "Sv", "kat", "rad", "L", "l", "eV", "Da", "bar", "Wh", "cal",
];

// Units used without prefixes: accepted non-SI units and a few common ones (atm, mmHg, r for revolutions).
const PLAIN_UNITS: [&str; 13] = [
    "sr", "min", "h", "d", "au", "ha", "t", "Np", "B", "dB", "atm", "mmHg", "r",
];

// Two-letter unit spellings that are practically never a product of two variables.
const CERTAIN_SHORT_UNITS: [&str; 16] = [
    "km", "kg", "cm", "mm", "Hz", "kJ", "kW", "kN", "kV", "kA", "MW", "MJ", "MV", "GW", "GJ", "mL",
];

// Longer unit spellings that are also ordinary words or other fixed names.
const AMBIGUOUS_LONG_UNITS: [&str; 5] = ["min", "bar", "kat", "dam", "cal"];

fn units() -> &'static HashSet<String> {
    static UNITS: OnceLock<HashSet<String>> = OnceLock::new();
    UNITS.get_or_init(|| {
        let mut units: HashSet<String> = PREFIXABLE_UNITS
            .iter()
            .chain(&PLAIN_UNITS)
            .map(|u| u.to_string())
            .collect();
        for prefix in SI_PREFIXES {
            for unit in PREFIXABLE_UNITS {
                units.insert(format!("{prefix}{unit}"));
            }
        }
        units
    })
}

pub fn is_unit_symbol(text: &str) -> bool {
    units().contains(text)
}

pub fn is_certain_unit(text: &str) -> bool {
    if !is_unit_symbol(text) {
        return false;
    }
    // dB, dm, dmol: a leading d is also the differential (\frac{dB}{dt}).
    if text.starts_with('d') {
        return false;
    }
    if text.chars().count() <= 2 {
        return CERTAIN_SHORT_UNITS.contains(&text);
    }
    !AMBIGUOUS_LONG_UNITS.contains(&text)
}

// The former unit shortcuts typed these as \operatorname{km}; they are rewritten to \mathrm{km}.
pub const LEGACY_OPERATOR_UNITS: [&str; 4] = ["mm", "cm", "km", "kg"];

pub struct FixedFunction {
    pub latex: String,
    /// Ambiguous names (lg = l·g, Re = Reynolds number) need an argument after them.
    pub certain: bool,
}

const BUILT_IN_FUNCTIONS: [&str; 30] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "coth", "exp", "ln", "log", "lim", "limsup", "liminf", "max", "min", "sup", "inf", "det",
    "dim", "ker", "gcd", "arg", "deg", "hom",
];

const OPERATORNAME_FUNCTIONS: [&str; 22] = [
    "lcm", "rank", "diag", "sgn", "erf", "erfc", "arccot", "sech", "csch", "arsinh", "arcosh",
    "artanh", "arcoth", "arcsec", "arccsc", "cosec",
    // Names a shorter function name would otherwise split (\sup p, co\ker, \log it, \arcsin h).
    "supp", "coker", "logit", "arcsinh", "arccosh", "arctanh",
];

const AMBIGUOUS_FUNCTIONS: [(&str, &str); 7] = [
    ("lg", "\\lg"),
    ("lb", "\\operatorname{lb}"),
    ("tr", "\\operatorname{tr}"),
    ("Tr", "\\operatorname{Tr}"),
    ("Re", "\\operatorname{Re}"),
    ("Im", "\\operatorname{Im}"),
    ("Pr", "\\Pr"),
];

pub fn fixed_functions() -> &'static HashMap<String, FixedFunction> {
    static FUNCTIONS: OnceLock<HashMap<String, FixedFunction>> = OnceLock::new();
    FUNCTIONS.get_or_init(|| {
        let mut map = HashMap::new();
        for name in BUILT_IN_FUNCTIONS {
            map.insert(
                name.to_string(),
                FixedFunction {
                    latex: format!("\\{name}"),
                    certain: true,
                },
            );
        }
        for name in OPERATORNAME_FUNCTIONS {
            map.insert(
                name.to_string(),
                FixedFunction {
                    latex: format!("\\operatorname{{{name}}}"),
                    certain: true,
                },
            );
        }
        for (name, latex) in AMBIGUOUS_FUNCTIONS {
            map.insert(
                name.to_string(),
                FixedFunction {
                    latex: latex.to_string(),
                    certain: false,
                },
            );
        }
        map.insert(
            "argmin".into(),
            FixedFunction {
                latex: "\\operatorname*{arg\\,min}".into(),
                certain: true,
            },
        );
        map.insert(
            "argmax".into(),
            FixedFunction {
                latex: "\\operatorname*{arg\\,max}".into(),
                certain: true,
            },
        );
        map
    })
}

pub fn fixed_function(name: &str) -> Option<&'static FixedFunction> {
    fixed_functions().get(name)
}

// Words used as descriptive subscripts (v_max, E_kin, T_eff).
pub const SUBSCRIPT_LABELS: [&str; 29] = [
    "max", "min", "eff", "tot", "avg", "mean", "in", "out", "ext", "int", "kin", "pot", "rel",
    "ref", "crit", "sat", "abs", "app", "obs", "exp", "th", "calc", "std", "rms", "eq", "ini",
    "fin", "net", "opt",
];

// Labels that are fixed names anywhere (IUPAC prints pH upright).
pub const CERTAIN_LABELS: [&str; 2] = ["pH", "pOH"];

// Typed doubled letters for the constants.
pub fn typed_constant(word: &str) -> Option<&'static str> {
    match word {
        "ee" => Some("\\mathrm{e}"),
        "ii" => Some("\\mathrm{i}"),
        "jj" => Some("\\mathrm{j}"),
        _ => None,
    }
}

const GREEK_NAMES: [&str; 40] = [
    "alpha",
    "beta",
    "gamma",
    "delta",
    "epsilon",
    "varepsilon",
    "zeta",
    "eta",
    "theta",
    "vartheta",
    "iota",
    "kappa",
    "lambda",
    "mu",
    "nu",
    "xi",
    "pi",
    "varpi",
    "rho",
    "varrho",
    "sigma",
    "varsigma",
    "tau",
    "upsilon",
    "phi",
    "varphi",
    "chi",
    "psi",
    "omega",
    "Gamma",
    "Delta",
    "Theta",
    "Lambda",
    "Xi",
    "Pi",
    "Sigma",
    "Upsilon",
    "Phi",
    "Psi",
    "Omega",
];

pub fn greek_word(word: &str) -> Option<String> {
    GREEK_NAMES.contains(&word).then(|| format!("\\{word}"))
}

pub fn greek_names() -> &'static [&'static str] {
    &GREEK_NAMES
}

// Symbols, relations, logic, sets and arrows typed by name. Only whole words convert.
pub const SYMBOL_WORDS: &[(&str, &str)] = &[
    ("infty", "\\infty"),
    ("infinity", "\\infty"),
    ("partial", "\\partial"),
    ("nabla", "\\nabla"),
    ("grad", "\\nabla"),
    ("ell", "\\ell"),
    ("hbar", "\\hbar"),
    ("angle", "\\angle"),
    ("degree", "\\degree"),
    ("therefore", "\\therefore"),
    ("because", "\\because"),
    ("forall", "\\forall"),
    ("exists", "\\exists"),
    ("nexists", "\\nexists"),
    ("emptyset", "\\emptyset"),
    ("aleph", "\\aleph"),
    ("land", "\\land"),
    ("lor", "\\lor"),
    ("neg", "\\neg"),
    ("implies", "\\implies"),
    ("iff", "\\iff"),
    ("cup", "\\cup"),
    ("cap", "\\cap"),
    ("union", "\\cup"),
    ("intersection", "\\cap"),
    ("setminus", "\\setminus"),
    ("ldots", "\\ldots"),
    ("cdots", "\\cdots"),
    ("vdots", "\\vdots"),
    ("ddots", "\\ddots"),
    ("NN", "\\mathbb{N}"),
    ("ZZ", "\\mathbb{Z}"),
    ("QQ", "\\mathbb{Q}"),
    ("RR", "\\mathbb{R}"),
    ("CC", "\\mathbb{C}"),
    ("plus", "+"),
    ("add", "+"),
    ("minus", "-"),
    ("subtract", "-"),
    ("times", "\\times"),
    ("mul", "\\times"),
    ("multiply", "\\times"),
    ("div", "\\div"),
    ("divide", "\\div"),
    ("eq", "="),
    ("equal", "="),
    ("pm", "\\pm"),
    ("plusminus", "\\pm"),
    ("mp", "\\mp"),
    ("minusplus", "\\mp"),
    ("cdot", "\\cdot"),
    ("ast", "\\ast"),
    ("asterisk", "\\ast"),
    ("star", "\\star"),
    ("circ", "\\circ"),
    ("bullet", "\\bullet"),
    ("geq", "\\geq"),
    ("gte", "\\geq"),
    ("leq", "\\leq"),
    ("lte", "\\leq"),
    ("neq", "\\neq"),
    ("propto", "\\propto"),
    ("prop", "\\propto"),
    ("approx", "\\approx"),
    ("equiv", "\\equiv"),
    ("sim", "\\sim"),
    ("simeq", "\\simeq"),
    ("cong", "\\cong"),
    ("doteq", "\\doteq"),
    ("prec", "\\prec"),
    ("preceq", "\\preceq"),
    ("succ", "\\succ"),
    ("succeq", "\\succeq"),
    ("in", "\\in"),
    ("notin", "\\notin"),
    ("subset", "\\subset"),
    ("subseteq", "\\subseteq"),
    ("sube", "\\subseteq"),
    ("supset", "\\supset"),
    ("supseteq", "\\supseteq"),
    ("supe", "\\supseteq"),
    ("parallel", "\\parallel"),
    ("perp", "\\perp"),
    ("mid", "\\mid"),
    ("nmid", "\\nmid"),
    ("to", "\\to"),
    ("approaches", "\\to"),
    ("mapsto", "\\mapsto"),
    ("uparrow", "\\uparrow"),
    ("downarrow", "\\downarrow"),
    ("rarr", "\\rightarrow"),
    ("larr", "\\leftarrow"),
    ("harr", "\\leftrightarrow"),
    ("uarr", "\\uparrow"),
    ("darr", "\\downarrow"),
    ("rArr", "\\Rightarrow"),
    ("lArr", "\\Leftarrow"),
    ("hArr", "\\Leftrightarrow"),
    ("diamond", "\\diamond"),
    ("square", "\\square"),
    // Big operators insert bare: limits are typed with _ and ^.
    ("sum", "\\sum"),
    ("prod", "\\prod"),
    ("int", "\\int"),
    ("iint", "\\iint"),
    ("iiint", "\\iiint"),
    ("oint", "\\oint"),
    ("mod", "\\bmod"),
];

pub fn symbol_word(word: &str) -> Option<&'static str> {
    SYMBOL_WORDS
        .iter()
        .find(|(w, _)| *w == word)
        .map(|(_, l)| *l)
}

const ACCENT_TEMPLATES: [&str; 15] = [
    "acute",
    "grave",
    "hat",
    "widehat",
    "bar",
    "overline",
    "vec",
    "tilde",
    "widetilde",
    "dot",
    "ddot",
    "dddot",
    "breve",
    "check",
    "mathring",
];

const TEMPLATES: [(&str, &str); 10] = [
    ("frac", "\\frac{\\placeholder{}}{\\placeholder{}}"),
    ("dfrac", "\\dfrac{\\placeholder{}}{\\placeholder{}}"),
    ("tfrac", "\\tfrac{\\placeholder{}}{\\placeholder{}}"),
    ("binom", "\\binom{\\placeholder{}}{\\placeholder{}}"),
    ("sqrt", "\\sqrt{\\placeholder{}}"),
    ("cbrt", "\\sqrt[3]{\\placeholder{}}"),
    ("nthroot", "\\sqrt[\\placeholder{}]{\\placeholder{}}"),
    ("ceil", "\\left\\lceil\\placeholder{}\\right\\rceil"),
    ("floor", "\\left\\lfloor\\placeholder{}\\right\\rfloor"),
    ("defint", "\\int_{\\placeholder{}}^{\\placeholder{}}"),
];

/// Templates: the caret goes into the first slot.
pub fn template_word(word: &str) -> Option<String> {
    if let Some((_, l)) = TEMPLATES.iter().find(|(w, _)| *w == word) {
        return Some(l.to_string());
    }
    ACCENT_TEMPLATES
        .contains(&word)
        .then(|| format!("\\{word}{{\\placeholder{{}}}}"))
}

/// The names of the quick escapes (Greek, symbols, templates, after-number words).
pub fn escape_names() -> Vec<&'static str> {
    let mut names: Vec<&str> = GREEK_NAMES.to_vec();
    names.extend(SYMBOL_WORDS.iter().map(|(w, _)| *w));
    names.extend(TEMPLATES.iter().map(|(w, _)| *w));
    names.extend(ACCENT_TEMPLATES);
    names.push("deg");
    names
}

/// deg after a number: 30 deg -> 30°.
pub fn after_number_word(word: &str) -> Option<&'static str> {
    (word == "deg").then_some("\\degree")
}

/// Symbol sequences (no letters), converted as they are typed.
pub const SYMBOL_SEQUENCES: &[(&str, &str)] = &[
    ("&", "\\&"),
    ("%", "\\%"),
    ("$", "\\$"),
    ("''", "^{\\doubleprime}"),
    ("'''", "^{\\prime\\prime\\prime}"),
    ("''''", "^{\\prime\\prime\\prime\\prime}"),
    ("∞", "\\infty"),
    ("∑", "\\sum"),
    ("∆", "\\differentialD"),
    ("∂", "\\differentialD"),
    ("&&", "\\land"),
    ("+-", "\\pm"),
    ("-+", "\\mp"),
    ("≠", "\\ne"),
    ("!=", "\\ne"),
    ("≥", "\\ge"),
    (">=", "\\ge"),
    ("≤", "\\le"),
    ("<=", "\\le"),
    ("<<", "\\ll"),
    (">>", "\\gg"),
    ("~~", "\\approx"),
    ("~=", "\\approx"),
    ("===", "\\equiv"),
    ("-=", "\\equiv"),
    ("≈", "\\approx"),
    ("?=", "\\questeq"),
    ("÷", "\\div"),
    ("¬", "\\neg"),
    (":=", "\\coloneq"),
    ("::", "\\Colon"),
    ("(:", "\\langle"),
    (":)", "\\rangle"),
    ("µ", "\\mu"),
    ("Ω", "\\omega"),
    (":.", "\\therefore"),
    ("...", "\\ldots"),
    ("+...", "+\\cdots"),
    ("-...", "-\\cdots"),
    ("->...", "\\to\\cdots"),
    ("-->...", "\\longrightarrow\\cdots"),
    ("->", "\\to"),
    ("<-", "\\leftarrow"),
    ("<->", "\\leftrightarrow"),
    ("|->", "\\mapsto"),
    ("-->", "\\longrightarrow"),
    ("<--", "\\longleftarrow"),
    ("=>", "\\Rightarrow"),
    ("==>", "\\Longrightarrow"),
    ("<==", "\\Longleftarrow"),
    ("<=>", "\\iff"),
    ("<==>", "\\Longleftrightarrow"),
    ("(.)", "\\odot"),
    ("(+)", "\\oplus"),
    ("(/)", "\\oslash"),
    ("(*)", "\\otimes"),
    ("(-)", "\\ominus"),
    ("||", "\\Vert"),
    ("*", "\\cdot"),
    ("**", "\\star"),
    ("***", "\\ast"),
    ("//", "\\slash"),
    ("\\\\", "\\backslash"),
    ("|><", "\\ltimes"),
    ("><|", "\\rtimes"),
    ("|><|", "\\bowtie"),
    ("-:", "\\div"),
    ("@", "\\circ"),
    ("^^", "\\wedge"),
    ("^^^", "\\bigwedge"),
    ("-<", "\\prec"),
    ("-<=", "\\preceq"),
    (">-=", "\\succeq"),
    ("_|_", "\\bot"),
    ("|--", "\\vdash"),
    ("|==", "\\models"),
    ("|__", "\\lfloor"),
    ("__|", "\\rfloor"),
    ("|~", "\\lceil"),
    ("~|", "\\rceil"),
    (">->", "\\rightarrowtail"),
    ("->>", "\\twoheadrightarrow"),
    (">->>", "\\twoheadrightarrowtail"),
];

pub fn symbol_sequence(s: &str) -> Option<&'static str> {
    SYMBOL_SEQUENCES
        .iter()
        .find(|(k, _)| *k == s)
        .map(|(_, v)| *v)
}
