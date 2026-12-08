//! LaTeX's own math (fontmath.ltx and the kernel): the characters of math mode, the symbol commands, the
//! characters and commands text mode knows. Its environments and commands with arguments are `latex_structures`.

use super::catalogue::{arrow, calculus, greek, matrix, physics, relation, set, structure};
use super::kinds::{
    style, Alphabet, Environment, Family,
    Limits::{self, Adjacent},
    OverPicture,
    Space::Muskip,
    Structure::{self, *},
};
use super::Class::{Bin, Close, Inner, Open, Ord, Punct, Rel, Space};
use super::{
    character, environment, structure, symbol, Command, Delimiter, Draw,
    Mode::{self, Both, Text},
    Package,
};

pub(super) const fn c(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    character(Package::Latex, names, class, char)
}

pub(super) const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Latex, names, class, char)
}

pub(super) const fn e(
    names: &'static [&'static str],
    args: &'static str,
    env: Environment,
) -> Command {
    environment(Package::Latex, names, args, env)
}

pub(super) const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Latex, names, args, s)
}

/// The array lengths `\setlength` may set before an array.
pub(super) const ARRAY_LENGTHS: &[&str] = &[
    "\\arraycolsep",
    "\\tabcolsep",
    "\\arrayrulewidth",
    "\\doublerulesep",
    "\\extrarowheight",
];

/// An upright operator name, not a function unless `function`.
pub(super) const fn operator(
    text: Option<&'static str>,
    limits: Limits,
    function: bool,
) -> Structure {
    Operator {
        text,
        limits,
        function,
        variant: "main",
        upright: false,
    }
}

pub(super) const fn fraktur_operator(text: &'static str) -> Structure {
    Operator {
        text: Some(text),
        limits: Adjacent,
        function: true,
        variant: "fraktur",
        upright: false,
    }
}

pub(super) const fn fraction(
    bar: bool,
    delims: Option<(&'static str, &'static str)>,
    style: Option<&'static str>,
) -> Structure {
    Fraction(super::kinds::Fraction::Command { bar, delims, style })
}

pub(super) const fn infix(bar: bool, delims: Option<(&'static str, &'static str)>) -> Structure {
    Fraction(super::kinds::Fraction::Infix {
        bar,
        delims,
        genfrac: false,
    })
}

/// An infix fraction amsmath sets with `\genfrac`.
pub(super) const fn genfrac_infix(delims: (&'static str, &'static str)) -> Structure {
    Fraction(super::kinds::Fraction::Infix {
        bar: false,
        delims: Some(delims),
        genfrac: true,
    })
}

pub(super) const WITH_DELIMS: &str = "m m m:delim m:delim";

pub(super) const fn sized(class: super::Class, size: u8) -> Structure {
    SizedDelimiter { class, size }
}

pub(super) const fn font(key: &'static str, default: &'static str) -> Structure {
    FontSetting { key, default }
}

pub(super) const fn text(set: &'static [(&'static str, &'static str)]) -> Structure {
    style(Some(Mode::Text), set)
}

/// A math alphabet of math mode.
pub(super) const fn math_alphabet(
    set: &'static [(&'static str, &'static str)],
    family: Family,
    written: &'static [&'static str],
) -> Structure {
    Style {
        mode: Some(Mode::Math),
        set,
        alphabet: Some(Alphabet { family, written }),
    }
}

// the style keys of math alphabets
pub(super) const UP: &[(&str, &str)] = &[("variant", "normal"), ("variantStyle", "up")];
pub(super) const SF: &[(&str, &str)] = &[("variant", "sans-serif"), ("variantStyle", "up")];
pub(super) const TT: &[(&str, &str)] = &[("variant", "monospace"), ("variantStyle", "up")];
pub(super) const CAL: &[(&str, &str)] = &[("variant", "calligraphic"), ("variantStyle", "up")];

/// The space of a named skip of TeX's math skips.
pub(super) const MUSKIP: Structure = Structure::Space(Muskip);

/// fontmath.ltx's delimiter of a symbol, from the symbols (`false`) or largesymbols (`true`) family.
pub(super) const fn fontmath(small: (bool, u8), large: (bool, u8)) -> Delimiter {
    Delimiter::Fontmath { small, large }
}

pub(super) const fn phantom(width: bool, height: bool, depth: bool) -> Structure {
    Phantom {
        width,
        height,
        depth,
    }
}

pub(super) const fn over(class: super::Class, picture: OverPicture) -> Structure {
    OverArrow {
        under: false,
        class,
        picture,
    }
}

pub(super) const fn under(class: super::Class, picture: OverPicture) -> Structure {
    OverArrow {
        under: true,
        class,
        picture,
    }
}

pub(super) const fn d(
    names: &'static [&'static str],
    args: &'static str,
    body: &'static str,
) -> Command {
    super::defined(Package::Latex, names, args, body)
}

pub const COMMANDS: &[Command] = &[
    // the characters of math mode
    c(&["0"], Ord, '0'),
    c(&["1"], Ord, '1'),
    c(&["2"], Ord, '2'),
    c(&["3"], Ord, '3'),
    c(&["4"], Ord, '4'),
    c(&["5"], Ord, '5'),
    c(&["6"], Ord, '6'),
    c(&["7"], Ord, '7'),
    c(&["8"], Ord, '8'),
    c(&["9"], Ord, '9'),
    c(&["/"], Ord, '/').editor(structure::LINEAR_FRACTION),
    c(&["@"], Ord, '@'),
    c(&["."], Ord, '.').editor(calculus::EVALBAR),
    c(&["?"], Ord, '?'),
    c(&["!"], Ord, '!'),
    c(&["A"], Ord, 'A'),
    c(&["B"], Ord, 'B'),
    c(&["C"], Ord, 'C'),
    c(&["D"], Ord, 'D'),
    c(&["E"], Ord, 'E'),
    c(&["F"], Ord, 'F'),
    c(&["G"], Ord, 'G'),
    c(&["H"], Ord, 'H'),
    c(&["I"], Ord, 'I'),
    c(&["J"], Ord, 'J'),
    c(&["K"], Ord, 'K'),
    c(&["L"], Ord, 'L'),
    c(&["M"], Ord, 'M'),
    c(&["N"], Ord, 'N'),
    c(&["O"], Ord, 'O'),
    c(&["P"], Ord, 'P'),
    c(&["Q"], Ord, 'Q'),
    c(&["R"], Ord, 'R'),
    c(&["S"], Ord, 'S'),
    c(&["T"], Ord, 'T'),
    c(&["U"], Ord, 'U'),
    c(&["V"], Ord, 'V'),
    c(&["W"], Ord, 'W'),
    c(&["X"], Ord, 'X'),
    c(&["Y"], Ord, 'Y'),
    c(&["Z"], Ord, 'Z'),
    c(&["a"], Ord, 'a'),
    c(&["b"], Ord, 'b'),
    c(&["c"], Ord, 'c').editor(physics::LIGHTSPEED),
    c(&["d"], Ord, 'd'),
    c(&["e"], Ord, 'e').editor(physics::ELECTRONCHARGE),
    c(&["f"], Ord, 'f'),
    c(&["g"], Ord, 'g').editor(physics::METRIC_TENSOR),
    c(&["h"], Ord, 'h').editor(physics::PLANCK),
    c(&["i"], Ord, 'i'),
    c(&["j"], Ord, 'j'),
    c(&["k"], Ord, 'k').editor(physics::KB),
    c(&["l"], Ord, 'l'),
    c(&["m"], Ord, 'm'),
    c(&["n"], Ord, 'n'),
    c(&["o"], Ord, 'o'),
    c(&["p"], Ord, 'p'),
    c(&["q"], Ord, 'q'),
    c(&["r"], Ord, 'r'),
    c(&["s"], Ord, 's'),
    c(&["t"], Ord, 't'),
    c(&["u"], Ord, 'u'),
    c(&["v"], Ord, 'v'),
    c(&["w"], Ord, 'w'),
    c(&["x"], Ord, 'x'),
    c(&["y"], Ord, 'y'),
    c(&["z"], Ord, 'z'),
    // the symbol commands, and characters among them: a typed character is read as the first entry of its character
    s(&["forall"], Ord, '\u{2200}').editor(set::FORALL),
    s(&["exists"], Ord, '\u{2203}').editor(set::EXISTS),
    s(&["mid"], Rel, '\u{2223}').editor(relation::MID),
    s(&["top"], Ord, '\u{22a4}').editor(set::TOP),
    s(&["bot"], Ord, '\u{22a5}').editor(set::BOT),
    s(&["#"], Ord, '#').mode(Both),
    s(&["&"], Ord, '&').mode(Both),
    s(&["spadesuit"], Ord, '\u{2660}'),
    s(&["heartsuit"], Ord, '\u{2661}'),
    s(&["diamondsuit"], Ord, '\u{2662}'),
    s(&["clubsuit"], Ord, '\u{2663}'),
    s(&["flat"], Ord, '\u{266d}'),
    s(&["natural"], Ord, '\u{266e}'),
    s(&["sharp"], Ord, '\u{266f}'),
    s(&["backslash"], Ord, '\\').mode(Both),
    s(&["nabla"], Ord, '\u{2207}').editor(calculus::NABLA),
    s(&["partial"], Ord, '\u{2202}').editor(calculus::PARTIAL),
    s(&["ell"], Ord, '\u{2113}').editor(physics::REDUCED_COMPTON),
    s(&["hbar"], Ord, '\u{210f}').editor(physics::HBAR),
    s(&["pounds"], Ord, '\u{00a3}'),
    s(&["rightarrow", "to"], Rel, '\u{2192}').editor(arrow::TO),
    s(&["leftarrow", "gets"], Rel, '\u{2190}').editor(arrow::LEFTARROW),
    s(&["Rightarrow"], Rel, '\u{21d2}').editor(arrow::RIGHTARROW),
    s(&["Leftarrow"], Rel, '\u{21d0}').editor(arrow::LEFTARROW_2),
    s(&["longrightarrow"], Rel, '\u{27f6}').editor(arrow::LONGRIGHTARROW),
    s(&["longleftarrow"], Rel, '\u{27f5}').editor(arrow::LONGLEFTARROW),
    s(&["Longrightarrow"], Rel, '\u{27f9}').editor(arrow::LONGRIGHTARROW_2),
    s(&["Longleftarrow"], Rel, '\u{27f8}').editor(arrow::LONGLEFTARROW_2),
    s(&["longleftrightarrow"], Rel, '\u{27f7}').editor(arrow::LONGLEFTRIGHTARROW),
    s(&["Longleftrightarrow"], Rel, '\u{27fa}').editor(arrow::LONGLEFTRIGHTARROW_2),
    s(&["mapsto"], Rel, '\u{21a6}').editor(arrow::MAPSTO),
    s(&["longmapsto"], Rel, '\u{27fc}').editor(arrow::LONGMAPSTO),
    s(&["uparrow"], Rel, '\u{2191}').editor(arrow::UPARROW),
    s(&["downarrow"], Rel, '\u{2193}').editor(arrow::DOWNARROW),
    s(&["Uparrow"], Rel, '\u{21d1}'),
    s(&["Downarrow"], Rel, '\u{21d3}'),
    s(&["updownarrow"], Rel, '\u{2195}').editor(arrow::UPDOWNARROW),
    s(&["Updownarrow"], Rel, '\u{21d5}'),
    s(&["hookrightarrow"], Rel, '\u{21aa}').editor(arrow::HOOKRIGHTARROW),
    s(&["hookleftarrow"], Rel, '\u{21a9}').editor(arrow::HOOKLEFTARROW),
    s(&["rightharpoonup"], Rel, '\u{21c0}').editor(arrow::RIGHTHARPOONUP),
    s(&["leftharpoonup"], Rel, '\u{21bc}').editor(arrow::LEFTHARPOONUP),
    s(&["rightharpoondown"], Rel, '\u{21c1}').editor(arrow::RIGHTHARPOONDOWN),
    s(&["leftharpoondown"], Rel, '\u{21bd}').editor(arrow::LEFTHARPOONDOWN),
    s(&["searrow"], Rel, '\u{2198}').editor(arrow::SEARROW),
    s(&["nearrow"], Rel, '\u{2197}').editor(arrow::NEARROW),
    s(&["swarrow"], Rel, '\u{2199}').editor(arrow::SWARROW),
    s(&["nwarrow"], Rel, '\u{2196}').editor(arrow::NWARROW),
    s(&["bigtriangleup"], Bin, '\u{25b3}'),
    s(&["bigtriangledown"], Bin, '\u{25bd}'),
    // in text `\{` writes {, so it comes before `\lbrace`
    s(&["{"], Open, '{')
        .mode(Both)
        .delimiter(Delimiter::Like("\\lbrace"))
        .editor(structure::BRACES),
    s(&["}"], Close, '}')
        .mode(Both)
        .right_delim()
        .delimiter(Delimiter::Like("\\rbrace")),
    s(&["lbrace"], Open, '{').mode(Both),
    s(&["rbrace"], Close, '}').mode(Both).right_delim(),
    s(&["langle"], Open, '\u{27e8}').editor(physics::BRA),
    s(&["rangle"], Close, '\u{27e9}')
        .right_delim()
        .editor(physics::KET),
    s(&["lfloor"], Open, '\u{230a}').editor(structure::FLOOR),
    s(&["rfloor"], Close, '\u{230b}').right_delim(),
    s(&["lceil"], Open, '\u{2308}').editor(structure::CEIL),
    s(&["rceil"], Close, '\u{2309}').right_delim(),
    s(&["vert"], Ord, '\u{2223}'),
    // LaTeX's `\|` is `\Vert`
    s(&["|"], Ord, '\u{2225}')
        .recorded_as("Vert")
        .editor(structure::DOUBLE_VERTICAL_BAR),
    s(&["Vert"], Ord, '\u{2225}').editor(structure::VERT_DOUBLE),
    s(&["lbrack"], Open, '[').mode(Both),
    s(&["rbrack"], Close, ']').mode(Both).right_delim(),
    c(&["("], Open, '(').editor(structure::PARENTHESES),
    c(&[")"], Close, ')').right_delim(),
    c(&["["], Open, '[').editor(structure::BRACKETS),
    c(&["]"], Close, ']').right_delim(),
    s(&["lgroup"], Open, '\u{27ee}'),
    s(&["rgroup"], Close, '\u{27ef}').right_delim(),
    s(&["lmoustache"], Open, '\u{23b0}'),
    s(&["rmoustache"], Close, '\u{23b1}').right_delim(),
    s(&["arrowvert"], Ord, '\u{23d0}').delimiter(fontmath((false, 0x6a), (true, 0x3c))),
    s(&["Arrowvert"], Ord, '\u{2016}').delimiter(fontmath((false, 0x6b), (true, 0x3d))),
    s(&["bracevert"], Ord, '\u{23aa}').delimiter(fontmath((true, 0x3e), (true, 0x3e))),
    c(&["+"], Bin, '+'),
    c(&["-"], Bin, '\u{2212}'),
    c(&["\u{2212}"], Bin, '\u{2212}'),
    s(&["pm"], Bin, '\u{00b1}').editor(relation::PLUSMINUS),
    s(&["mp"], Bin, '\u{2213}').editor(relation::MINUSPLUS),
    c(&["*"], Bin, '\u{2217}'),
    s(&["times"], Bin, '\u{00d7}').editor(relation::TIMES),
    s(&["div"], Bin, '\u{00f7}').editor(relation::DIV),
    s(&["cdot"], Bin, '\u{22c5}').editor(matrix::DOTPRODUCT),
    s(&["cap"], Bin, '\u{2229}').editor(set::CAP),
    s(&["cup"], Bin, '\u{222a}').editor(set::CUP),
    // binary operators as LaTeX defines them (\mathchar"2274 ...), not operators
    s(&["sqcup"], Bin, '\u{2294}'),
    s(&["sqcap"], Bin, '\u{2293}'),
    s(&["uplus"], Bin, '\u{228e}'),
    s(&["wr"], Bin, '\u{2240}'),
    s(&["amalg"], Bin, '\u{2a3f}'),
    s(&["setminus"], Bin, '\u{2216}').editor(set::SETMINUS),
    s(&["land", "wedge"], Bin, '\u{2227}').editor(set::LAND),
    s(&["lor", "vee"], Bin, '\u{2228}').editor(set::LOR),
    s(&["circ"], Bin, '\u{2218}').editor(relation::CIRC),
    s(&["bigcirc"], Bin, '\u{25ef}'),
    s(&["bullet"], Bin, '\u{2219}').editor(relation::BULLET),
    s(&["oplus"], Bin, '\u{2295}').editor(physics::DIRECTSUM),
    s(&["ominus"], Bin, '\u{2296}'),
    s(&["otimes"], Bin, '\u{2297}').editor(physics::TENSORPRODUCT),
    s(&["odot"], Bin, '\u{2299}'),
    s(&["oslash"], Bin, '\u{2298}'),
    s(&["triangleleft"], Bin, '\u{25c3}'),
    s(&["triangleright"], Bin, '\u{25b9}'),
    s(&["dagger"], Bin, '\u{2020}').editor(physics::DAGGER),
    s(&["dag"], Bin, '\u{2020}'),
    s(&["ddag"], Bin, '\u{2021}'),
    s(&["ddagger"], Bin, '\u{2021}').editor(physics::DDAGGER),
    s(&["ast"], Bin, '\u{2217}'),
    s(&["star"], Bin, '\u{22c6}').editor(relation::STAR),
    s(&["diamond"], Bin, '\u{22c4}').editor(relation::DIAMOND),
    s(&["surd"], Ord, '\u{221a}'),
    s(&["S"], Ord, '\u{00a7}'),
    s(&["infty"], Ord, '\u{221e}').editor(calculus::INFTY),
    s(&["prime"], Ord, '\u{2032}'),
    s(&["angle"], Ord, '\u{2220}').editor(relation::ANGLE),
    c(&["`"], Ord, '\u{2018}').mode(Both),
    s(&["$"], Ord, '$').mode(Both),
    s(&["%"], Ord, '%').mode(Both),
    s(&["_"], Ord, '_').mode(Both),
    s(&["alpha"], Ord, '\u{03b1}').editor(greek::ALPHA),
    s(&["beta"], Ord, '\u{03b2}').editor(greek::BETA),
    s(&["gamma"], Ord, '\u{03b3}').editor(greek::GAMMA),
    s(&["delta"], Ord, '\u{03b4}').editor(greek::DELTA),
    s(&["epsilon"], Ord, '\u{03f5}').editor(greek::EPSILON),
    s(&["varepsilon"], Ord, '\u{03b5}').editor(greek::VAREPSILON),
    s(&["zeta"], Ord, '\u{03b6}').editor(greek::ZETA),
    s(&["eta"], Ord, '\u{03b7}').editor(greek::ETA),
    s(&["theta"], Ord, '\u{03b8}').editor(greek::THETA),
    s(&["vartheta"], Ord, '\u{03d1}').editor(greek::VARTHETA),
    s(&["iota"], Ord, '\u{03b9}').editor(greek::IOTA),
    s(&["kappa"], Ord, '\u{03ba}').editor(greek::KAPPA),
    s(&["lambda"], Ord, '\u{03bb}').editor(greek::LAMBDA),
    s(&["mu"], Ord, '\u{03bc}').editor(greek::MU),
    s(&["nu"], Ord, '\u{03bd}').editor(greek::NU),
    s(&["xi"], Ord, '\u{03be}').editor(greek::XI),
    s(&["pi"], Ord, '\u{03c0}').editor(greek::PI),
    s(&["varpi"], Ord, '\u{03d6}').editor(greek::VARPI),
    s(&["rho"], Ord, '\u{03c1}').editor(greek::RHO),
    s(&["varrho"], Ord, '\u{03f1}').editor(greek::VARRHO),
    s(&["sigma"], Ord, '\u{03c3}').editor(greek::SIGMA),
    s(&["varsigma"], Ord, '\u{03c2}').editor(greek::VARSIGMA),
    s(&["tau"], Ord, '\u{03c4}').editor(greek::TAU),
    s(&["phi"], Ord, '\u{03d5}').editor(greek::PHI),
    s(&["varphi"], Ord, '\u{03c6}').editor(greek::VARPHI),
    s(&["upsilon"], Ord, '\u{03c5}').editor(greek::UPSILON),
    s(&["chi"], Ord, '\u{03c7}').editor(greek::CHI),
    s(&["psi"], Ord, '\u{03c8}').editor(greek::PSI),
    s(&["omega"], Ord, '\u{03c9}').editor(greek::OMEGA),
    s(&["Gamma"], Ord, '\u{0393}').editor(greek::GAMMA_2),
    s(&["Delta"], Ord, '\u{0394}').editor(greek::DELTA_2),
    s(&["Theta"], Ord, '\u{0398}').editor(greek::THETA_2),
    s(&["Lambda"], Ord, '\u{039b}').editor(greek::LAMBDA_2),
    s(&["Xi"], Ord, '\u{039e}').editor(greek::XI_2),
    s(&["Pi"], Ord, '\u{03a0}').editor(greek::PI_2),
    s(&["Sigma"], Ord, '\u{03a3}').editor(greek::SIGMA_2),
    s(&["Upsilon"], Ord, '\u{03a5}'),
    s(&["Phi"], Ord, '\u{03a6}').editor(greek::PHI_2),
    s(&["Psi"], Ord, '\u{03a8}').editor(greek::PSI_2),
    s(&["Omega"], Ord, '\u{03a9}').editor(greek::OMEGA_2),
    s(&["emptyset"], Ord, '\u{2205}').editor(set::EMPTYSET),
    c(&["="], Rel, '=').editor(relation::EQUAL),
    c(&["<"], Rel, '<').editor(relation::LT),
    c(&[">"], Rel, '>').editor(relation::GT),
    s(&["le", "leq"], Rel, '\u{2264}').editor(relation::LEQ),
    s(&["ge", "geq"], Rel, '\u{2265}').editor(relation::GEQ),
    s(&["ll"], Rel, '\u{226a}').editor(relation::LL),
    s(&["gg"], Rel, '\u{226b}').editor(relation::GG),
    c(&[":"], Rel, ':'),
    s(&["cong"], Rel, '\u{2245}').editor(relation::CONG),
    s(&["equiv"], Rel, '\u{2261}').editor(relation::EQUIV),
    s(&["prec"], Rel, '\u{227a}').editor(relation::PREC),
    s(&["preceq"], Rel, '\u{2aaf}').editor(relation::PRECEQ),
    s(&["succ"], Rel, '\u{227b}').editor(relation::SUCC),
    s(&["succeq"], Rel, '\u{2ab0}').editor(relation::SUCCEQ),
    s(&["perp"], Rel, '\u{27c2}').editor(relation::PERP),
    s(&["propto"], Rel, '\u{221d}').editor(relation::PROPTO),
    s(&["smile"], Rel, '\u{2323}').editor(relation::SMILE),
    s(&["frown"], Rel, '\u{2322}').editor(relation::FROWN),
    s(&["sim"], Rel, '\u{223c}').editor(relation::SIM),
    s(&["doteq"], Rel, '\u{2250}').editor(relation::DOTEQ),
    s(&["bowtie"], Rel, '\u{22c8}').editor(relation::BOWTIE),
    s(&["asymp"], Rel, '\u{224d}').editor(relation::ASYMP),
    s(&["sqsubseteq"], Rel, '\u{2291}'),
    s(&["sqsupseteq"], Rel, '\u{2292}'),
    s(&["approx"], Rel, '\u{2248}').editor(relation::APPROX),
    s(&["leftrightarrow"], Rel, '\u{2194}').editor(arrow::LEFTRIGHTARROW),
    s(&["Leftrightarrow"], Rel, '\u{21d4}').editor(arrow::LEFTRIGHTARROW_2),
    s(&["models"], Rel, '\u{22a8}').editor(relation::MODELS),
    s(&["vdash"], Rel, '\u{22a2}').editor(relation::VDASH),
    s(&["dashv"], Rel, '\u{22a3}').editor(relation::DASHV),
    s(&["in"], Rel, '\u{2208}').editor(set::IN),
    s(&["notin"], Rel, '\u{2209}').editor(set::NOTIN),
    s(&["ni", "owns"], Rel, '\u{220b}').editor(set::NI),
    s(&["subset"], Rel, '\u{2282}').editor(set::SUBSET),
    s(&["supset"], Rel, '\u{2283}').editor(set::SUPSET),
    s(&["subseteq"], Rel, '\u{2286}').editor(set::SUBSETEQ),
    s(&["supseteq"], Rel, '\u{2287}').editor(set::SUPSETEQ),
    s(&["parallel"], Rel, '\u{2225}').editor(relation::PARALLEL),
    s(&["simeq"], Rel, '\u{2243}').editor(relation::SIMEQ),
    s(&["lnot", "neg"], Rel, '\u{00ac}').ams().editor(set::NEG),
    s(&["triangle"], Rel, '\u{25b3}')
        .ams()
        .editor(relation::TRIANGLE),
    s(&["wp"], Ord, '\u{2118}'),
    s(&["aleph"], Ord, '\u{2135}'),
    s(&[" "], Space, '\u{00a0}'),
    c(&["~"], Space, '\u{00a0}'),
    s(&["colon"], Punct, ':'),
    s(&["cdotp"], Punct, '\u{22c5}'),
    s(&["vdots"], Ord, '\u{22ee}'),
    s(&["ldotp"], Punct, '.'),
    c(&[","], Punct, ','),
    c(&[";"], Punct, ';'),
    s(&["cdots"], Inner, '\u{22ef}').draw(Draw::Dots(super::kinds::Dots::Centered)),
    s(&["ddots"], Inner, '\u{22f1}'),
    s(&["ldots"], Inner, '\u{2026}').mode(Both),
    s(&["mathellipsis"], Inner, '\u{2026}'),
    s(&["/"], Ord, '/'),
    c(&["|"], Ord, '\u{2223}').editor(structure::ABSOLUTE),
    s(&["imath"], Ord, '\u{0131}'),
    s(&["jmath"], Ord, '\u{0237}'),
    c(&["'"], Ord, '\u{2032}'),
    // text mode only; in text the first entry of a character is its LaTeX (so `"` comes after `''`)
    c(&[" "], Ord, ' ').mode(Text),
    c(&["-"], Ord, '-').mode(Text),
    s(&["textunderscore"], Ord, '_').mode(Text),
    s(&["textbraceleft"], Ord, '{').mode(Text),
    s(&["textbraceright"], Ord, '}').mode(Text),
    s(&["nobreakspace"], Ord, '\u{00a0}').mode(Text),
    s(&[" "], Ord, '\u{00a0}').mode(Text),
    s(&["textellipsis"], Ord, '\u{2026}').mode(Text),
    c(&["'"], Ord, '\u{2019}').mode(Text),
    c(&["``"], Ord, '\u{201c}').mode(Text),
    c(&["''"], Ord, '\u{201d}').mode(Text),
    s(&["textasciicircum"], Ord, '^').mode(Text),
    s(&["textasciitilde"], Ord, '~').mode(Text),
    s(&["textasteriskcentered"], Ord, '*').mode(Text),
    s(&["textbackslash"], Ord, '\\').mode(Text),
    s(&["textbullet"], Ord, '\u{2022}').mode(Text),
    s(&["textdollar"], Ord, '$').mode(Text),
    s(&["textsterling"], Ord, '\u{00a3}').mode(Text),
    s(&["textdagger"], Ord, '\u{2020}').mode(Text),
    s(&["textdaggerdbl"], Ord, '\u{2021}').mode(Text),
    c(&["\u{2013}"], Ord, '\u{2013}').mode(Text),
    c(&["\u{2014}"], Ord, '\u{2014}').mode(Text),
    c(&["\u{2018}"], Ord, '\u{2018}').mode(Text),
    c(&["\u{2019}"], Ord, '\u{2019}').mode(Text),
    c(&["\u{201c}"], Ord, '\u{201c}').mode(Text),
    c(&["\u{201d}"], Ord, '\u{201d}').mode(Text),
    s(&["ss"], Ord, '\u{00df}').mode(Text),
    s(&["ae"], Ord, '\u{00e6}').mode(Text),
    s(&["oe"], Ord, '\u{0153}').mode(Text),
    s(&["AE"], Ord, '\u{00c6}').mode(Text),
    s(&["OE"], Ord, '\u{0152}').mode(Text),
    s(&["O"], Ord, '\u{00d8}').mode(Text),
    s(&["i"], Ord, '\u{0131}').mode(Text),
    s(&["j"], Ord, '\u{0237}').mode(Text),
    s(&["aa"], Ord, '\u{00e5}').mode(Text),
    s(&["AA"], Ord, '\u{00c5}').mode(Text),
    c(&["\""], Ord, '\u{201d}').mode(Both),
];
