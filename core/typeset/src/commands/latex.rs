//! LaTeX's own math (fontmath.ltx and the kernel): the characters of math mode, the symbol commands, the
//! characters and commands text mode knows, and LaTeX's environments.

use super::kinds::{
    big_operator, fills, integral, rows, style, Alphabet,
    Cell::Multicolumn,
    Environment, Family,
    Fraction::{Above, InfixDelims},
    Limits::{self, Adjacent, OverUnder},
    MathStyle::{Display, Script, ScriptScript},
    OverPicture,
    Rows::{Array, Eqnarray, Equation, One},
    Space::{Muskip, Named, NoBreak, Value},
    Stack::Class,
    Structure::{self, *},
    TableRule::{Columns, Full},
    FUNCTION_NAME,
};
use super::Class::{Bin, Close, Inner, Open, Ord, Punct, Rel, Space};
use super::{
    character, environment, recorded, structure, symbol, Command, Delimiter, Draw,
    Mode::{self, Both, Text},
    Package,
};

const fn c(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    character(Package::Latex, names, class, char)
}

const fn s(names: &'static [&'static str], class: super::Class, char: char) -> Command {
    symbol(Package::Latex, names, class, char)
}

const fn e(names: &'static [&'static str], args: &'static str, env: Environment) -> Command {
    environment(Package::Latex, names, args, env)
}

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Latex, names, args, s)
}

/// The array lengths `\setlength` may set before an array.
const ARRAY_LENGTHS: &[&str] = &[
    "\\arraycolsep",
    "\\tabcolsep",
    "\\arrayrulewidth",
    "\\doublerulesep",
    "\\extrarowheight",
];

/// An upright operator name, not a function unless `function`.
const fn operator(text: Option<&'static str>, limits: Limits, function: bool) -> Structure {
    Operator {
        text,
        limits,
        function,
        variant: "main",
        upright: false,
    }
}

const fn fraktur_operator(text: &'static str) -> Structure {
    Operator {
        text: Some(text),
        limits: Adjacent,
        function: true,
        variant: "fraktur",
        upright: false,
    }
}

const fn fraction(
    bar: bool,
    delims: Option<(&'static str, &'static str)>,
    style: Option<&'static str>,
) -> Structure {
    Fraction(super::kinds::Fraction::Command { bar, delims, style })
}

const fn infix(bar: bool, delims: Option<(&'static str, &'static str)>) -> Structure {
    Fraction(super::kinds::Fraction::Infix {
        bar,
        delims,
        genfrac: false,
    })
}

/// An infix fraction amsmath sets with `\genfrac`.
const fn genfrac_infix(delims: (&'static str, &'static str)) -> Structure {
    Fraction(super::kinds::Fraction::Infix {
        bar: false,
        delims: Some(delims),
        genfrac: true,
    })
}

const WITH_DELIMS: &str = "m m m:delim m:delim";

const fn sized(class: super::Class, size: u8) -> Structure {
    SizedDelimiter { class, size }
}

const fn font(key: &'static str, default: &'static str) -> Structure {
    FontSetting { key, default }
}

const fn text(set: &'static [(&'static str, &'static str)]) -> Structure {
    style(Some(Mode::Text), set)
}

/// A math alphabet of math mode.
const fn math_alphabet(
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

/// The space of a named skip of TeX's math skips.
const MUSKIP: Structure = Structure::Space(Muskip);

/// fontmath.ltx's delimiter of a symbol, from the symbols (`false`) or largesymbols (`true`) family.
const fn fontmath(small: (bool, u8), large: (bool, u8)) -> Delimiter {
    Delimiter::Fontmath { small, large }
}

const IT: &[(&str, &str)] = &[
    ("fontSeries", "m"),
    ("fontShape", "it"),
    ("fontFamily", "roman"),
    // for math mode
    ("variantStyle", "italic"),
];

const fn phantom(width: bool, height: bool, depth: bool) -> Structure {
    Phantom {
        width,
        height,
        depth,
    }
}

const fn over(class: super::Class, picture: OverPicture) -> Structure {
    OverArrow {
        under: false,
        class,
        picture,
    }
}

const fn under(class: super::Class, picture: OverPicture) -> Structure {
    OverArrow {
        under: true,
        class,
        picture,
    }
}

const fn d(names: &'static [&'static str], args: &'static str, body: &'static str) -> Command {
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
    c(&["/"], Ord, '/'),
    c(&["@"], Ord, '@'),
    c(&["."], Ord, '.'),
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
    c(&["c"], Ord, 'c'),
    c(&["d"], Ord, 'd'),
    c(&["e"], Ord, 'e'),
    c(&["f"], Ord, 'f'),
    c(&["g"], Ord, 'g'),
    c(&["h"], Ord, 'h'),
    c(&["i"], Ord, 'i'),
    c(&["j"], Ord, 'j'),
    c(&["k"], Ord, 'k'),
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
    s(&["forall"], Ord, '\u{2200}'),
    s(&["exists"], Ord, '\u{2203}'),
    s(&["mid"], Rel, '\u{2223}'),
    s(&["top"], Ord, '\u{22a4}'),
    s(&["bot"], Ord, '\u{22a5}'),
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
    s(&["nabla"], Ord, '\u{2207}'),
    s(&["partial"], Ord, '\u{2202}'),
    s(&["ell"], Ord, '\u{2113}'),
    s(&["hbar"], Ord, '\u{210f}'),
    s(&["pounds"], Ord, '\u{00a3}'),
    s(&["rightarrow", "to"], Rel, '\u{2192}'),
    s(&["leftarrow", "gets"], Rel, '\u{2190}'),
    s(&["Rightarrow"], Rel, '\u{21d2}'),
    s(&["Leftarrow"], Rel, '\u{21d0}'),
    s(&["longrightarrow"], Rel, '\u{27f6}'),
    s(&["longleftarrow"], Rel, '\u{27f5}'),
    s(&["Longrightarrow"], Rel, '\u{27f9}'),
    s(&["Longleftarrow"], Rel, '\u{27f8}'),
    s(&["longleftrightarrow"], Rel, '\u{27f7}'),
    s(&["Longleftrightarrow"], Rel, '\u{27fa}'),
    s(&["mapsto"], Rel, '\u{21a6}'),
    s(&["longmapsto"], Rel, '\u{27fc}'),
    s(&["uparrow"], Rel, '\u{2191}'),
    s(&["downarrow"], Rel, '\u{2193}'),
    s(&["Uparrow"], Rel, '\u{21d1}'),
    s(&["Downarrow"], Rel, '\u{21d3}'),
    s(&["updownarrow"], Rel, '\u{2195}'),
    s(&["Updownarrow"], Rel, '\u{21d5}'),
    s(&["hookrightarrow"], Rel, '\u{21aa}'),
    s(&["hookleftarrow"], Rel, '\u{21a9}'),
    s(&["rightharpoonup"], Rel, '\u{21c0}'),
    s(&["leftharpoonup"], Rel, '\u{21bc}'),
    s(&["rightharpoondown"], Rel, '\u{21c1}'),
    s(&["leftharpoondown"], Rel, '\u{21bd}'),
    s(&["searrow"], Rel, '\u{2198}'),
    s(&["nearrow"], Rel, '\u{2197}'),
    s(&["swarrow"], Rel, '\u{2199}'),
    s(&["nwarrow"], Rel, '\u{2196}'),
    s(&["bigtriangleup"], Bin, '\u{25b3}'),
    s(&["bigtriangledown"], Bin, '\u{25bd}'),
    // in text `\{` writes {, so it comes before `\lbrace`
    s(&["{"], Open, '{')
        .mode(Both)
        .delimiter(Delimiter::Like("\\lbrace")),
    s(&["}"], Close, '}')
        .mode(Both)
        .right_delim()
        .delimiter(Delimiter::Like("\\rbrace")),
    s(&["lbrace"], Open, '{').mode(Both),
    s(&["rbrace"], Close, '}').mode(Both).right_delim(),
    s(&["langle"], Open, '\u{27e8}'),
    s(&["rangle"], Close, '\u{27e9}').right_delim(),
    s(&["lfloor"], Open, '\u{230a}'),
    s(&["rfloor"], Close, '\u{230b}').right_delim(),
    s(&["lceil"], Open, '\u{2308}'),
    s(&["rceil"], Close, '\u{2309}').right_delim(),
    s(&["vert"], Ord, '\u{2223}'),
    // LaTeX's `\|` is `\Vert`
    s(&["|"], Ord, '\u{2225}').recorded_as("Vert"),
    s(&["Vert"], Ord, '\u{2225}'),
    s(&["lbrack"], Open, '[').mode(Both),
    s(&["rbrack"], Close, ']').mode(Both).right_delim(),
    c(&["("], Open, '('),
    c(&[")"], Close, ')').right_delim(),
    c(&["["], Open, '['),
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
    s(&["pm"], Bin, '\u{00b1}'),
    s(&["mp"], Bin, '\u{2213}'),
    c(&["*"], Bin, '\u{2217}'),
    s(&["times"], Bin, '\u{00d7}'),
    s(&["div"], Bin, '\u{00f7}'),
    s(&["cdot"], Bin, '\u{22c5}'),
    s(&["cap"], Bin, '\u{2229}'),
    s(&["cup"], Bin, '\u{222a}'),
    s(&["setminus"], Bin, '\u{2216}'),
    s(&["land", "wedge"], Bin, '\u{2227}'),
    s(&["lor", "vee"], Bin, '\u{2228}'),
    s(&["circ"], Bin, '\u{2218}'),
    s(&["bigcirc"], Bin, '\u{25ef}'),
    s(&["bullet"], Bin, '\u{2219}'),
    s(&["oplus"], Bin, '\u{2295}'),
    s(&["ominus"], Bin, '\u{2296}'),
    s(&["otimes"], Bin, '\u{2297}'),
    s(&["odot"], Bin, '\u{2299}'),
    s(&["oslash"], Bin, '\u{2298}'),
    s(&["triangleleft"], Bin, '\u{25c3}'),
    s(&["triangleright"], Bin, '\u{25b9}'),
    s(&["dagger"], Bin, '\u{2020}'),
    s(&["dag"], Bin, '\u{2020}'),
    s(&["ddag"], Bin, '\u{2021}'),
    s(&["ddagger"], Bin, '\u{2021}'),
    s(&["ast"], Bin, '\u{2217}'),
    s(&["star"], Bin, '\u{22c6}'),
    s(&["diamond"], Bin, '\u{22c4}'),
    s(&["surd"], Ord, '\u{221a}'),
    s(&["S"], Ord, '\u{00a7}'),
    s(&["infty"], Ord, '\u{221e}'),
    s(&["prime"], Ord, '\u{2032}'),
    s(&["angle"], Ord, '\u{2220}'),
    c(&["`"], Ord, '\u{2018}').mode(Both),
    s(&["$"], Ord, '$').mode(Both),
    s(&["%"], Ord, '%').mode(Both),
    s(&["_"], Ord, '_').mode(Both),
    s(&["alpha"], Ord, '\u{03b1}'),
    s(&["beta"], Ord, '\u{03b2}'),
    s(&["gamma"], Ord, '\u{03b3}'),
    s(&["delta"], Ord, '\u{03b4}'),
    s(&["epsilon"], Ord, '\u{03f5}'),
    s(&["varepsilon"], Ord, '\u{03b5}'),
    s(&["zeta"], Ord, '\u{03b6}'),
    s(&["eta"], Ord, '\u{03b7}'),
    s(&["theta"], Ord, '\u{03b8}'),
    s(&["vartheta"], Ord, '\u{03d1}'),
    s(&["iota"], Ord, '\u{03b9}'),
    s(&["kappa"], Ord, '\u{03ba}'),
    s(&["lambda"], Ord, '\u{03bb}'),
    s(&["mu"], Ord, '\u{03bc}'),
    s(&["nu"], Ord, '\u{03bd}'),
    s(&["xi"], Ord, '\u{03be}'),
    s(&["pi"], Ord, '\u{03c0}'),
    s(&["varpi"], Ord, '\u{03d6}'),
    s(&["rho"], Ord, '\u{03c1}'),
    s(&["varrho"], Ord, '\u{03f1}'),
    s(&["sigma"], Ord, '\u{03c3}'),
    s(&["varsigma"], Ord, '\u{03c2}'),
    s(&["tau"], Ord, '\u{03c4}'),
    s(&["phi"], Ord, '\u{03d5}'),
    s(&["varphi"], Ord, '\u{03c6}'),
    s(&["upsilon"], Ord, '\u{03c5}'),
    s(&["chi"], Ord, '\u{03c7}'),
    s(&["psi"], Ord, '\u{03c8}'),
    s(&["omega"], Ord, '\u{03c9}'),
    s(&["Gamma"], Ord, '\u{0393}'),
    s(&["Delta"], Ord, '\u{0394}'),
    s(&["Theta"], Ord, '\u{0398}'),
    s(&["Lambda"], Ord, '\u{039b}'),
    s(&["Xi"], Ord, '\u{039e}'),
    s(&["Pi"], Ord, '\u{03a0}'),
    s(&["Sigma"], Ord, '\u{03a3}'),
    s(&["Upsilon"], Ord, '\u{03a5}'),
    s(&["Phi"], Ord, '\u{03a6}'),
    s(&["Psi"], Ord, '\u{03a8}'),
    s(&["Omega"], Ord, '\u{03a9}'),
    s(&["emptyset"], Ord, '\u{2205}'),
    c(&["="], Rel, '='),
    c(&["<"], Rel, '<'),
    c(&[">"], Rel, '>'),
    s(&["le", "leq"], Rel, '\u{2264}'),
    s(&["ge", "geq"], Rel, '\u{2265}'),
    s(&["ll"], Rel, '\u{226a}'),
    s(&["gg"], Rel, '\u{226b}'),
    c(&[":"], Rel, ':'),
    s(&["cong"], Rel, '\u{2245}'),
    s(&["equiv"], Rel, '\u{2261}'),
    s(&["prec"], Rel, '\u{227a}'),
    s(&["preceq"], Rel, '\u{2aaf}'),
    s(&["succ"], Rel, '\u{227b}'),
    s(&["succeq"], Rel, '\u{2ab0}'),
    s(&["perp"], Rel, '\u{27c2}'),
    s(&["propto"], Rel, '\u{221d}'),
    s(&["smile"], Rel, '\u{2323}'),
    s(&["frown"], Rel, '\u{2322}'),
    s(&["sim"], Rel, '\u{223c}'),
    s(&["doteq"], Rel, '\u{2250}'),
    s(&["bowtie"], Rel, '\u{22c8}'),
    s(&["asymp"], Rel, '\u{224d}'),
    s(&["sqsubseteq"], Rel, '\u{2291}'),
    s(&["sqsupseteq"], Rel, '\u{2292}'),
    s(&["approx"], Rel, '\u{2248}'),
    s(&["leftrightarrow"], Rel, '\u{2194}'),
    s(&["Leftrightarrow"], Rel, '\u{21d4}'),
    s(&["models"], Rel, '\u{22a8}'),
    s(&["vdash"], Rel, '\u{22a2}'),
    s(&["dashv"], Rel, '\u{22a3}'),
    s(&["in"], Rel, '\u{2208}'),
    s(&["notin"], Rel, '\u{2209}'),
    s(&["ni", "owns"], Rel, '\u{220b}'),
    s(&["subset"], Rel, '\u{2282}'),
    s(&["supset"], Rel, '\u{2283}'),
    s(&["subseteq"], Rel, '\u{2286}'),
    s(&["supseteq"], Rel, '\u{2287}'),
    s(&["parallel"], Rel, '\u{2225}'),
    s(&["simeq"], Rel, '\u{2243}'),
    s(&["lnot", "neg"], Rel, '\u{00ac}').ams(),
    s(&["triangle"], Rel, '\u{25b3}').ams(),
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
    c(&["|"], Ord, '\u{2223}'),
    s(&["imath"], Ord, '\u{0131}'),
    s(&["jmath"], Ord, '\u{0237}'),
    c(&["'"], Ord, '\u{2032}'),
    // text mode only; in text the first entry of a character is its LaTeX (so `"` comes after `''`)
    c(&[" "], Ord, ' ').mode(Text),
    // a `!` in text is written `\!`, which reads back as the negative thin space
    s(&["!"], Ord, '!').mode(Text).write_only(),
    c(&["-"], Ord, '-').mode(Text),
    s(&["textunderscore"], Ord, '_').mode(Text),
    s(&["textbraceleft"], Ord, '{').mode(Text),
    s(&["textbraceright"], Ord, '}').mode(Text),
    s(&["nobreakspace"], Ord, '\u{00a0}').mode(Text),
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
    // environments
    // the older \(...\) and \[...\]
    e(
        &["math"],
        "",
        rows(One {
            center: false,
            display: false,
        })
        .root(),
    ),
    e(
        &["displaymath"],
        "",
        rows(One {
            center: false,
            display: true,
        })
        .root(),
    ),
    // a text environment, here with math content too
    e(
        &["center"],
        "",
        rows(One {
            center: true,
            display: false,
        })
        .root(),
    ),
    e(&["equation"], "", rows(Equation { display: true })),
    e(&["eqnarray"], "", rows(Eqnarray).root().lines()),
    e(&["eqnarray*"], "", rows(Eqnarray).root().lines()),
    e(&["array"], "m:colspec", rows(Array)),
    // LaTeX's tabular (\text{\begin{tabular}{|l|r|}...}): its cells are text
    e(&["tabular"], "m:colspec", rows(Array).text()),
    // commands with arguments, switches
    // operator names
    f(&["arg"], "", FUNCTION_NAME),
    f(&["deg"], "", FUNCTION_NAME),
    f(&["dim"], "", FUNCTION_NAME),
    f(&["exp"], "", FUNCTION_NAME),
    f(&["gcd"], "", FUNCTION_NAME),
    f(&["hom"], "", FUNCTION_NAME),
    f(&["inf"], "", FUNCTION_NAME),
    f(&["ker"], "", FUNCTION_NAME),
    f(&["lg"], "", FUNCTION_NAME),
    f(&["Pr"], "", FUNCTION_NAME),
    f(&["sup"], "", FUNCTION_NAME),
    f(&["lim"], "", operator(None, OverUnder, false)),
    // with limits
    f(&["det"], "", operator(None, OverUnder, true)),
    f(&["max"], "", operator(None, OverUnder, true)),
    f(&["min"], "", operator(None, OverUnder, true)),
    f(&["Re"], "", fraktur_operator("\u{211c}")),
    f(&["Im"], "", fraktur_operator("\u{2111}")),
    // big operators with limits
    f(&["sum"], "", big_operator('\u{2211}')),
    f(&["prod"], "", big_operator('\u{220f}')),
    f(&["bigcup"], "", big_operator('\u{22c3}')),
    f(&["bigcap"], "", big_operator('\u{22c2}')),
    f(&["coprod"], "", big_operator('\u{2210}')),
    f(&["bigvee"], "", big_operator('\u{22c1}')),
    f(&["bigwedge"], "", big_operator('\u{22c0}')),
    f(&["biguplus"], "", big_operator('\u{2a04}')),
    f(&["bigotimes"], "", big_operator('\u{2a02}')),
    f(&["bigoplus"], "", big_operator('\u{2a01}')),
    f(&["bigodot"], "", big_operator('\u{2a00}')),
    f(&["bigsqcup"], "", big_operator('\u{2a06}')),
    f(&["intop"], "", big_operator('\u{222b}')),
    // a symbol that does not grow
    f(
        &["smallint"],
        "",
        operator(Some("\u{222b}"), Adjacent, false),
    ),
    // no limits (larger in display style, centered on the axis)
    f(&["int"], "", integral('\u{222b}', false)),
    f(&["oint"], "", integral('\u{222e}', false)),
    f(&["sqcup"], "", integral('\u{2294}', false)),
    f(&["sqcap"], "", integral('\u{2293}', false)),
    f(&["uplus"], "", integral('\u{228e}', false)),
    f(&["wr"], "", integral('\u{2240}', false)),
    f(&["amalg"], "", integral('\u{2a3f}', false)),
    f(&["mathop"], "m", MathOperator).mode(Both),
    f(&["mathbin"], "m", MathClass(Bin)).mode(Both),
    f(&["mathrel"], "m", MathClass(Rel)).mode(Both),
    f(&["mathopen"], "m", MathClass(Open)).mode(Both),
    f(&["mathclose"], "m", MathClass(Close)).mode(Both),
    f(&["mathpunct"], "m", MathClass(Punct)).mode(Both),
    f(&["mathord"], "m", MathClass(Ord)).mode(Both),
    f(&["mathinner"], "m", MathClass(Inner)).mode(Both),
    // roots, fractions
    f(&["sqrt"], "o m:expression", Radical),
    f(
        &["frac"],
        "m:expression m:expression",
        fraction(true, None, None),
    ),
    f(&["over"], "", infix(true, None)).mode(Both),
    f(&["atop"], "", infix(false, None)).mode(Both),
    f(&["choose"], "", infix(false, Some(("(", ")")))).mode(Both),
    f(&["brace"], "", genfrac_infix(("\\lbrace", "\\rbrace"))).mode(Both),
    f(&["brack"], "", genfrac_infix(("\\lbrack", "\\rbrack"))).mode(Both),
    f(
        &["overwithdelims"],
        WITH_DELIMS,
        Fraction(InfixDelims { bar: true }),
    )
    .mode(Both),
    f(
        &["atopwithdelims"],
        WITH_DELIMS,
        Fraction(InfixDelims { bar: false }),
    )
    .mode(Both),
    f(&["above"], "m m m:value", Fraction(Above { delims: false })).mode(Both),
    f(
        &["abovewithdelims"],
        "m m m:delim m:delim m:value",
        Fraction(Above { delims: true }),
    )
    .mode(Both),
    // delimiters
    f(&["middle"], "m:delim", Middle),
    f(&["bigl"], "m:delim", sized(Open, 1)).mode(Both),
    f(&["Bigl"], "m:delim", sized(Open, 2)).mode(Both),
    f(&["biggl"], "m:delim", sized(Open, 3)).mode(Both),
    f(&["Biggl"], "m:delim", sized(Open, 4)).mode(Both),
    f(&["bigr"], "m:delim", sized(Close, 1)).mode(Both),
    f(&["Bigr"], "m:delim", sized(Close, 2)).mode(Both),
    f(&["biggr"], "m:delim", sized(Close, 3)).mode(Both),
    f(&["Biggr"], "m:delim", sized(Close, 4)).mode(Both),
    f(&["bigm"], "m:delim", sized(Rel, 1)).mode(Both),
    f(&["Bigm"], "m:delim", sized(Rel, 2)).mode(Both),
    f(&["biggm"], "m:delim", sized(Rel, 3)).mode(Both),
    f(&["Biggm"], "m:delim", sized(Rel, 4)).mode(Both),
    f(&["big"], "m:delim", sized(Ord, 1)).mode(Both),
    f(&["Big"], "m:delim", sized(Ord, 2)).mode(Both),
    f(&["bigg"], "m:delim", sized(Ord, 3)).mode(Both),
    f(&["Bigg"], "m:delim", sized(Ord, 4)).mode(Both),
    // spaces
    f(&["!"], "", MUSKIP).mode(Both),
    f(&[","], "", MUSKIP).mode(Both),
    f(&[":"], "", MUSKIP).mode(Both),
    f(&[";"], "", MUSKIP).mode(Both),
    f(&[">"], "", Structure::Space(Named)).mode(Both),
    f(&["enskip"], "", Structure::Space(Named)).mode(Both),
    f(&["enspace"], "", Structure::Space(Named)).mode(Both),
    f(&["quad"], "", Structure::Space(Named)).mode(Both),
    f(&["qquad"], "", Structure::Space(Named)).mode(Both),
    f(&["space"], "", Structure::Space(Named)).mode(Both),
    // \nobreak (\penalty10000): nothing visible
    f(&["nobreak"], "", Structure::Space(NoBreak)).mode(Both),
    // in any units, braced or not; \hspace* is the same without line breaking
    f(
        &["hspace"],
        "m:value",
        Structure::Space(Value { mu: false }),
    )
    .mode(Both),
    f(
        &["hspace*"],
        "m:value",
        Structure::Space(Value { mu: false }),
    )
    .mode(Both),
    f(&["kern"], "m:value", Structure::Space(Value { mu: false })).mode(Both),
    f(&["mkern"], "m:value", Structure::Space(Value { mu: true })).mode(Both),
    f(&["mskip"], "m:value", Structure::Space(Value { mu: true })).mode(Both),
    f(&["hskip"], "m:value", Structure::Space(Value { mu: false })).mode(Both),
    f(&["not"], "m:math", Negation { equals: false }).mode(Both),
    f(&["ne", "neq"], "", Negation { equals: true }).mode(Both),
    // math styles: \displaystyle and \textstyle keep the size but change the layout
    f(&["displaystyle"], "m:rest", MathStyle(Display)).mode(Both),
    f(
        &["textstyle"],
        "m:rest",
        MathStyle(super::kinds::MathStyle::Text),
    )
    .mode(Both),
    f(&["scriptstyle"], "m:rest", MathStyle(Script)).mode(Both),
    f(&["scriptscriptstyle"], "m:rest", MathStyle(ScriptScript)).mode(Both),
    f(&["mathchoice"], "m:math m:math m:math m:math", MathChoice).mode(Both),
    // the sizes are absolute: \Large\Large x is not twice as large; allowed in math and text mode
    f(&["tiny"], "", Size(1)).mode(Both),
    f(&["scriptsize"], "", Size(2)).mode(Both),
    f(&["footnotesize"], "", Size(3)).mode(Both),
    f(&["small"], "", Size(4)).mode(Both),
    f(&["normalsize"], "", Size(5)).mode(Both),
    f(&["large"], "", Size(6)).mode(Both),
    f(&["Large"], "", Size(7)).mode(Both),
    f(&["LARGE"], "", Size(8)).mode(Both),
    f(&["huge"], "", Size(9)).mode(Both),
    f(&["Huge"], "", Size(10)).mode(Both),
    // fonts: \fontseries, \fontshape, \fontfamily and \selectfont only work in text mode; the font commands
    // take effect at once, so \selectfont does nothing
    f(&["fontseries"], "m:string", font("fontSeries", "auto")).mode(Text),
    f(&["fontshape"], "m:string", font("fontShape", "auto")).mode(Text),
    f(&["fontfamily"], "m:string", font("fontFamily", "roman")).mode(Text),
    f(&["selectfont"], "", style(None, &[])).mode(Text),
    // \bf works in any mode; as in LaTeX 2.09 it overrides the shape and family
    f(
        &["bf"],
        "m:rest*",
        style(
            None,
            &[
                ("fontSeries", "b"),
                ("fontShape", "n"),
                ("fontFamily", "roman"),
            ],
        ),
    )
    .mode(Both),
    f(&["it"], "m:rest*", style(None, IT)).mode(Both),
    // \rmfamily, \sffamily and \ttfamily do nothing in math mode in LaTeX
    f(
        &["rmfamily"],
        "m:rest*",
        style(None, &[("fontFamily", "roman")]),
    )
    .mode(Both),
    f(
        &["sffamily"],
        "m:rest*",
        style(None, &[("fontFamily", "sans-serif")]),
    )
    .mode(Both),
    f(
        &["ttfamily"],
        "m:rest*",
        style(None, &[("fontFamily", "monospace")]),
    )
    .mode(Both),
    f(&["bfseries"], "m:rest*", text(&[("fontSeries", "b")])).mode(Both),
    f(&["mdseries"], "m:rest*", text(&[("fontSeries", "m")])).mode(Both),
    f(&["upshape"], "m:rest*", text(&[("fontShape", "n")])).mode(Both),
    f(&["slshape"], "m:rest*", text(&[("fontShape", "sl")])).mode(Both),
    f(&["scshape"], "m:rest*", text(&[("fontShape", "sc")])).mode(Both),
    f(&["textbf"], "m:text*", text(&[("fontSeries", "b")])).mode(Both),
    f(&["textmd"], "m:text*", text(&[("fontSeries", "m")])).mode(Both),
    f(&["textup"], "m:text*", text(&[("fontShape", "n")])).mode(Both),
    // the normal font of the body text, not necessarily roman
    f(
        &["textnormal"],
        "m:text*",
        text(&[("fontShape", "n"), ("fontSeries", "m")]),
    )
    .mode(Both),
    f(&["textsl"], "m:text*", text(&[("fontShape", "sl")])).mode(Both),
    f(&["textit"], "m:text*", text(&[("fontShape", "it")])).mode(Both),
    f(&["textsc"], "m:text*", text(&[("fontShape", "sc")])).mode(Both),
    f(&["textrm"], "m:text*", text(&[("fontFamily", "roman")])).mode(Both),
    f(
        &["textsf"],
        "m:text*",
        text(&[("fontFamily", "sans-serif")]),
    )
    .mode(Both),
    f(&["texttt"], "m:text*", text(&[("fontFamily", "monospace")])).mode(Both),
    // \mathbf does nothing in text mode; \mathnormal has the italic correction, \mathit not
    f(
        &["mathbf"],
        "m:math*",
        math_alphabet(
            &[("variant", "normal"), ("variantStyle", "bold")],
            Family::Bf,
            &[],
        ),
    )
    .mode(Both),
    f(
        &["mathit"],
        "m:math*",
        math_alphabet(
            &[("variant", "main"), ("variantStyle", "italic")],
            Family::It,
            &["ams-italic", "main-italic"],
        ),
    )
    .mode(Both),
    f(
        &["mathnormal"],
        "m:math*",
        math_alphabet(
            &[("variant", "normal"), ("variantStyle", "italic")],
            Family::Mi,
            &["normal-italic"],
        ),
    )
    .mode(Both),
    f(
        &["mathrm"],
        "m:math*",
        math_alphabet(
            &[("variant", "normal"), ("variantStyle", "up")],
            Family::Rm,
            &["normal-up", "ams-up", "main-up"],
        ),
    )
    .mode(Both),
    f(
        &["mathsf"],
        "m:math*",
        math_alphabet(
            &[("variant", "sans-serif"), ("variantStyle", "up")],
            Family::Sf,
            &["sans-serif", "sans-serif-uo"],
        ),
    )
    .mode(Both),
    f(
        &["mathtt"],
        "m:math*",
        math_alphabet(
            &[("variant", "monospace"), ("variantStyle", "up")],
            Family::Tt,
            &["monospace", "monospace-uo"],
        ),
    )
    .mode(Both),
    // \mathcal is upright in LaTeX (it does nothing in text mode); \bm makes it bold
    f(
        &["mathcal"],
        "m:math*",
        super::kinds::alphabet(
            None,
            &[("variant", "calligraphic"), ("variantStyle", "up")],
            Family::Cal,
            &["calligraphic", "calligraphic-uo"],
        ),
    )
    .mode(Both),
    f(&["em"], "m:rest", Emphasis { switch: true }).mode(Both),
    f(&["emph"], "m", Emphasis { switch: false }).mode(Both),
    f(&["ensuremath"], "m:math", Wrapped { math: true }).mode(Both),
    // boxes: \mbox is a rough synonym of \text, the font of the running text
    f(
        &["mbox"],
        "m:text",
        TextBox {
            options: false,
            frame: false,
        },
    ),
    f(
        &["fbox"],
        "m:text",
        TextBox {
            options: false,
            frame: true,
        },
    ),
    f(
        &["hbox"],
        "m:text",
        TextBox {
            options: false,
            frame: false,
        },
    ),
    f(
        &["framebox"],
        "o:value o:string m:text",
        TextBox {
            options: true,
            frame: true,
        },
    ),
    f(&["raisebox"], "m:value m:text", Raise { lower: false }).mode(Both),
    f(&["raise"], "m:value m", Raise { lower: false }).mode(Both),
    f(&["lower"], "m:value m", Raise { lower: true }).mode(Both),
    // the atom keeps no source of its own
    f(
        &["rlap"],
        "m",
        Lap {
            align: "right",
            verbatim: false,
            math: false,
        },
    )
    .mode(Both),
    f(
        &["llap"],
        "m",
        Lap {
            align: "left",
            verbatim: false,
            math: false,
        },
    )
    .mode(Both),
    f(&["smash"], "o:string m", Smash).mode(Both),
    f(&["vphantom"], "m", phantom(true, false, false)).mode(Both),
    f(&["hphantom"], "m", phantom(false, true, true)).mode(Both),
    f(&["phantom"], "m", phantom(false, false, false)).mode(Both),
    f(&["rule"], "o:value m:value m:value", Rule).mode(Both),
    f(&["char"], "m:value", CharCode).mode(Both),
    f(&["the"], "m:value", Register).mode(Both),
    // over and under the body
    f(&["overline"], "m", Line { under: false }).mode(Both),
    f(&["underline"], "m", Line { under: true }).mode(Both),
    f(&["stackrel"], "o m m", Stack(Class("rel"))).mode(Both),
    f(
        &["overrightarrow"],
        "m",
        over(Rel, OverPicture::Arrow(fills::RIGHT)),
    )
    .mode(Both),
    f(
        &["overleftarrow"],
        "m",
        over(Rel, OverPicture::Arrow(fills::LEFT)),
    )
    .mode(Both),
    f(&["overbrace"], "m", over(Ord, OverPicture::Brace)).mode(Both),
    f(&["underbrace"], "m", under(Ord, OverPicture::Brace)).mode(Both),
    // accents
    f(&["acute"], "m", Accent { char: '\u{02ca}' }).mode(Both),
    f(&["grave"], "m", Accent { char: '\u{02cb}' }).mode(Both),
    f(&["dot"], "m", Accent { char: '\u{02d9}' }).mode(Both),
    f(&["ddot"], "m", Accent { char: '\u{00a8}' }).mode(Both),
    f(&["mathring"], "m", Accent { char: '\u{02da}' }).mode(Both),
    f(&["tilde"], "m", Accent { char: '\u{007e}' }).mode(Both),
    f(&["bar"], "m", Accent { char: '\u{02c9}' }).mode(Both),
    f(&["breve"], "m", Accent { char: '\u{02d8}' }).mode(Both),
    f(&["check"], "m", Accent { char: '\u{02c7}' }).mode(Both),
    f(&["hat"], "m", Accent { char: '\u{005e}' }).mode(Both),
    f(&["vec"], "m", Accent { char: '\u{20d7}' }).mode(Both),
    f(&["widehat"], "m", WideAccent).mode(Both),
    f(&["widetilde"], "m", WideAccent).mode(Both),
    // plain TeX's \displaylines: its content as the rows of one column
    f(&["displaylines"], "", DisplayLines).mode(Both),
    f(&["label"], "m:string", Label),
    f(&["nonumber"], "", NoTag),
    d(&["thinspace"], "", "\\,"),
    d(&["negthinspace"], "", "\\!"),
    d(
        &["strut"],
        "",
        "\\phantom{\\rule[0.3\\baselineskip]{0}{0.7\\baselineskip}}",
    )
    .expand()
    .capture(),
    d(&["mathstrut"], "", "\\vphantom{(}").expand().capture(),
    d(&["liminf"], "", "\\operatorname*{lim\\,inf}")
        .expand()
        .capture(),
    d(&["limsup"], "", "\\operatorname*{lim\\,sup}")
        .expand()
        .capture(),
    // read by the parser: table rules and cells, settings kept as written
    f(&["hline"], "", TableRule(Full { dashed: false })),
    f(&["cline"], "m", TableRule(Columns { dashed: false })),
    f(&["multicolumn"], "m m", Cell(Multicolumn)),
    f(
        &["setlength"],
        "m m",
        LengthSetting {
            lengths: ARRAY_LENGTHS,
        },
    ),
    f(
        &["def"],
        "m m",
        MacroDefinition {
            lengths: &["\\arraystretch"],
        },
    ),
    f(&["newcommand"], "m m", MacroDefinition { lengths: &[] }),
    f(&["renewcommand"], "m m", MacroDefinition { lengths: &[] }),
    f(&["providecommand"], "m m", MacroDefinition { lengths: &[] }),
    // drawn only from the recorded data (fontmath.ltx's pieces and symbols, latex.ltx's \mathsterling ...)
    r(&["relbar"]),
    r(&["Relbar"]),
    r(&["joinrel"]),
    r(&["lhook"]),
    r(&["rhook"]),
    r(&["mapstochar"]),
    r(&["braceld"]),
    r(&["bracelu"]),
    r(&["bracerd"]),
    r(&["braceru"]),
    r(&["ointop"]),
    r(&["sqrtsign"]),
    r(&["mathdollar"]),
    r(&["mathparagraph"]),
    r(&["mathsection"]),
    r(&["mathsterling"]),
    r(&["mathunderscore"]),
];

const fn r(names: &'static [&'static str]) -> Command {
    recorded(Package::Latex, names)
}
