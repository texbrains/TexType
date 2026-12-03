//! The kinds of entries that are more than a symbol, with their parameters. What each kind does is in parse/ and
//! layout/; neither compares a command name.

use super::{Class, Mode, Package};

/// A command with arguments, or one that changes the style or mode: one of a closed set of kinds. The parser
/// builds each kind's atom in parse/kinds, the layout lays it out by its kind and parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Structure {
    /// an operator name (`\sin`, `\lim`): its text (None: the name), limits, whether a fence after it is its
    /// argument, the font variant, upright
    Operator {
        text: Option<&'static str>,
        limits: Limits,
        function: bool,
        variant: &'static str,
        upright: bool,
    },
    /// a big operator of one character (`\sum`, `\int`); `oval`: when the profile has no recording of it, drawn
    /// as this recorded operator with a contour oval over its signs (as the app's export draws `\oiiint`)
    BigOperator {
        char: char,
        limits: Limits,
        variant: Option<&'static str>,
        oval: Option<&'static str>,
    },
    /// `\mathop{x}`
    MathOperator,
    /// `\operatorname{x}`, its limits
    OperatorName {
        limits: Limits,
    },
    /// the argument as an atom of a class (`\mathbin`)
    MathClass(Class),
    /// `\sqrt[n]{x}`
    Radical,
    Fraction(Fraction),
    /// `\middle|`
    Middle,
    /// `\bigl(`: the class and the size (1 to 4)
    SizedDelimiter {
        class: Class,
        size: u8,
    },
    Space(Space),
    /// the negation slash: `\not` over its argument, or `\ne` (`equals`)
    Negation {
        equals: bool,
    },
    /// the style for what follows or for the argument: in a mode, these style keys set; a math alphabet's family
    Style {
        mode: Option<Mode>,
        set: &'static [(&'static str, &'static str)],
        alphabet: Option<Alphabet>,
    },
    /// unicode-math's alphabets (`\symbf` ...): each character of the argument drawn by its kind with the
    /// profile's fonts
    UnicodeAlphabet(UnicodeAlphabet),
    /// a font size (1 `\tiny` to 10 `\Huge`)
    Size(u8),
    /// a text font key from the argument (`\fontseries`), or its default
    FontSetting {
        key: &'static str,
        default: &'static str,
    },
    /// the argument in bold symbols (`\boldsymbol`, `\bm`); `written`: the command bold symbols are written back
    /// with
    Bold {
        written: bool,
    },
    /// `\color`, and `\textcolor` (`argument`: the coloured material is its argument; written back with it)
    Color {
        argument: bool,
    },
    /// `\colorbox`: the background as a style
    ColorBox,
    /// `\fcolorbox`
    FrameColorBox,
    /// MathJax's `\bbox[options]{x}`
    BBox,
    /// `\boxed`
    Boxed,
    /// `\text`: its argument in text mode
    Text,
    /// a text argument in an hbox (`\mbox`, `\fbox`, `\hbox`); with `options`, `[width][position]` first
    /// (`\framebox`); `frame`: in a frame (`\fbox`)
    TextBox {
        options: bool,
        frame: bool,
    },
    /// `\displaystyle` ...: the rest of the group in this style
    MathStyle(MathStyle),
    /// `\em` (a `switch` for the rest of the group) and `\emph`
    Emphasis {
        switch: bool,
    },
    /// the argument kept with the command (`\error`, `\ang`); `math`: written with the body in math mode
    /// (`\ensuremath`)
    Wrapped {
        math: bool,
    },
    /// the argument with a tooltip in a mode
    Tooltip {
        content: Mode,
    },
    /// a class, id, style or link for the argument; `written`: written back with it; `verbatim`: the atom keeps
    /// the command's source (MathJax's `\class`, `\cssId` and KaTeX's `\htmlData` do not)
    Annotation {
        written: bool,
        verbatim: bool,
    },
    /// `\mathchoice`
    MathChoice,
    /// `\char`, `\unicode`
    CharCode,
    /// `\rule`
    Rule,
    /// `\overline`, `\underline`
    Line {
        under: bool,
    },
    Stack(Stack),
    /// an invisible argument whose width, height or depth are smashed
    Phantom {
        width: bool,
        height: bool,
        depth: bool,
    },
    /// `\smash[t|b]{x}`
    Smash,
    /// an overlap aligned `left`, `right` or `center`; `verbatim`: the atom keeps the command's source (LaTeX's
    /// `\llap` and `\rlap` do not); `math`: its argument is math in the current style (mathtools' `\mathllap`),
    /// else LaTeX's box (text, or math in text style)
    Lap {
        align: &'static str,
        verbatim: bool,
        math: bool,
    },
    /// a raised (or `lower`ed) box
    Raise {
        lower: bool,
    },
    /// a macro's argument inside its expansion (`\kernelmacroarg`)
    Slot,
    /// a math accent of one character
    Accent {
        char: char,
    },
    /// a wide accent, its picture named after the command and the body's length
    WideAccent,
    /// an arc over or under the body
    Arc {
        under: bool,
    },
    /// `\utilde`
    UnderTilde,
    /// a text accent of plain.tex: the accented letters, else the fallback
    TextAccent {
        letters: &'static [&'static str],
        accented: &'static [&'static str],
        fallback: AccentFallback,
    },
    /// MathJax's `\enclose`
    Enclose,
    /// the strikes of cancel.sty
    Cancel {
        notations: &'static [&'static str],
    },
    /// `\cancelto{value}{x}`
    CancelTo,
    /// a stretchy symbol over or under the body; the class of the result; how it is drawn
    OverArrow {
        under: bool,
        class: Class,
        picture: OverPicture,
    },
    /// an arrow with labels (`\xrightarrow[below]{above}`), drawn as amsmath's \ext@arrow
    ExtensibleArrow(ExtArrows),
    /// mathtools' `\overbracket`, `\underbracket`
    Bracket {
        under: bool,
    },
    /// `\the`
    Register,
    /// tensor.sty's `\indices` (`star`: `\indices*`)
    Indices {
        star: bool,
    },
    /// tensor.sty's `\tensor` (`star`: `\tensor*`)
    Tensor {
        star: bool,
    },
    /// `\ce`, and `\pu` (`units`)
    Chemistry {
        units: bool,
    },
    /// mhchem's arrows inside `\ce`
    ChemArrow,
    /// the prescripts' `\llap` inside `\ce`
    ChemLap,
    /// mhchem's small space inside `\ce` (`\mhchem@minispace`)
    ChemSpace,
    /// `\displaylines{...}`: rows of one column
    DisplayLines,
    /// `\substack`
    Substack,
    /// `\tag`; `parens`: the tag in parentheses (not `\tag*`)
    Tag {
        parens: bool,
    },
    /// `\label`
    Label,
    /// `\notag`, `\nonumber`
    NoTag,
    /// `\intertext`: a line of text between rows; `short`: mathtools' `\shortintertext` (smaller gaps)
    Intertext {
        short: bool,
    },
    // laid out by these kinds, not read as functions: the layouts of defined commands (`Defined::layout`)
    /// amsmath's `\pmod` (`parens` and `word`), `\pod` (`parens`), `\mod` (`word`)
    Modulo {
        parens: bool,
        word: bool,
    },
    /// amsmath's `\sideset`
    Sideset,
    /// amsbsy's `\pmb`: the argument overprinted three times
    Pmb,
    /// amsmath's dots, which look at the token after them
    Dots(Dots),
    /// mathtools' `\vcentcolon`: the colon as an operator in a relation
    CenteredColon,
    // read by the parser itself, not a function of the registry
    /// `\placeholder[id][default][locked]{value}`
    Placeholder,
    /// `\setlength{\register}{value}` of one of these lengths: kept as written, an invisible atom
    LengthSetting {
        lengths: &'static [&'static str],
    },
    /// `\newcommand{\name}{value}` ...: a register's new value, kept as written; with `\def`, also one of these
    /// lengths (`\def\arraystretch{1.5}`)
    MacroDefinition {
        lengths: &'static [&'static str],
    },
    /// a rule at the start of a table row (`\hline`, `\cmidrule(lr){1-2}`); its arguments are its signature (`o`,
    /// `d()`, `m`)
    TableRule(TableRule),
    /// a command at the start of a table cell, before its content (`\multicolumn{2}{c}{...}`)
    Cell(Cell),
}

impl Structure {
    /// Whether the parser reads the kind itself (not a function of the registry).
    pub fn read_by_parser(&self) -> bool {
        matches!(
            self,
            Structure::Placeholder
                | Structure::LengthSetting { .. }
                | Structure::MacroDefinition { .. }
                | Structure::TableRule(_)
                | Structure::Cell(_)
        )
    }

    /// Whether the atom keeps the command's source as written.
    pub fn verbatim(&self) -> bool {
        !matches!(
            self,
            Structure::Lap {
                verbatim: false,
                ..
            } | Structure::Annotation {
                verbatim: false,
                ..
            }
        )
    }
}

/// The commands a table cell may start with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// `\multicolumn{columns}{spec}{content}`
    Multicolumn,
    /// `\multirow[vpos]{rows}[bigstruts]{width}[vmove]{content}`, the content text
    Multirow,
    /// `\hdotsfor[spacing]{columns}`, no content
    Hdotsfor,
}

/// How a package reads a command with optional, delimited or variable arguments (xparse), and what it expands
/// to: a closed set, each read by code in parse/kinds/kernel_packages*.rs and kernel_siunitx.rs. The entry's
/// signature names the arguments; the reading follows the package's definition (quoted there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// physics `\quantity`: a size, then the first of `{...}`, `[...]`, `(...)`, `|...|`
    Quantity,
    /// physics `\pqty` ...: a star or a size, the argument in delimiters, after `function` (physics `\fbraces`)
    Braces {
        open: &'static str,
        close: &'static str,
        function: Option<&'static str>,
    },
    /// physics `\comm` ...: a star or a size, two arguments in delimiters, comma separated
    Bracket {
        open: &'static str,
        close: &'static str,
    },
    /// physics `\evaluated`: the bar after the argument (`[` or `(` before it in the delimited forms)
    Evaluated,
    /// physics `\matrixquantity`, `\smallmatrixquantity`: the matrix in the brackets the argument comes in
    MatrixQuantity { small: bool },
    /// physics `\pmqty` ...: the argument as the content of `environment` (its matrix generators written out),
    /// between `open` and `close` ("" none); `braces`: inside physics' `\braces` group (`\spmqty` is
    /// `\pqty{...}`), so an ordinary atom
    Matrix {
        environment: &'static str,
        open: &'static str,
        close: &'static str,
        braces: bool,
    },
    /// physics `\qq`: a text between quads
    QuadText,
    /// the argument (`#`) in a style; with `starred`, a star gives that one (physics `\vb`); `bbm`: its `\mathbb`
    /// is bbm.sty's outline alphabet (`\mathbbm`)
    Style {
        plain: &'static str,
        starred: Option<&'static str>,
        bbm: bool,
    },
    /// physics `\grad`, `\curl`, `\laplacian`: `op`, then the argument; `fbraced`: in physics `\fbraces`
    VectorOperator { op: &'static str, fbraced: bool },
    /// physics `\tr` ...: `op`, then the argument in braces, brackets or parentheses
    OpBraces { op: &'static str },
    /// physics `\pv`, `\PV`: the sign, then the argument as an ord
    PrincipalValue { sign: &'static str },
    /// physics `\trigbraces` after `op`: `[power](argument)`; `latex_defines`: LaTeX defines the name, only the
    /// form with both is the package's (`\sin x` stays LaTeX's)
    Trig {
        op: &'static str,
        latex_defines: bool,
    },
    /// physics `\differential`, `\variation`: the sign `d`
    Differential { d: &'static str },
    /// physics `\derivative`, `\functionalderivative`: the sign `d`
    Derivative { d: &'static str },
    /// physics `\partialderivative`
    PartialDerivative,
    /// physics `\bra`, and `\bra{a}\ket{b}` as their inner product
    Bra,
    /// physics `\ket`
    Ket,
    /// physics `\innerproduct`
    InnerProduct,
    /// braket.sty's `\braket{\phi|\psi}`: one argument with its own bar
    BraketBar,
    /// physics `\outerproduct`
    OuterProduct,
    /// physics `\expectationvalue`
    ExpectationValue,
    /// physics `\vev`
    VacuumExpectationValue,
    /// physics `\matrixelement`
    MatrixElement,
    /// braket.sty `\Braket`, `\Set`, `\set`: the argument split at its bars
    Bars(Bars),
    /// siunitx `\num`
    Number,
    /// siunitx `\qty`, `\SI`: a number and a unit; `strict`: only when the number is one (else not this form)
    NumberUnit { strict: bool },
    /// siunitx `\unit`, `\si`
    Unit,
    /// siunitx `\ang`
    Angle,
    /// siunitx `\numlist`
    NumberList,
    /// siunitx `\qtylist`, `\SIlist`
    NumberUnitList,
    /// siunitx `\numrange`
    NumberRange,
    /// siunitx `\qtyrange`, `\SIrange`
    NumberUnitRange,
}

/// braket.sty's commands that split their argument at its bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bars {
    /// `\Braket`: angle brackets, tall bars
    Braket,
    /// `\Set`: braces, tall bars
    BigSet,
    /// `\set`: braces, `\mid`
    SmallSet,
}

/// An operator name as LaTeX's `\sin`: upright, scripts beside it, a function.
pub const FUNCTION_NAME: Structure = Structure::Operator {
    text: None,
    limits: Limits::Adjacent,
    function: true,
    variant: "main",
    upright: true,
};

/// A big operator with limits (`\sum`).
pub const fn big_operator(char: char) -> Structure {
    Structure::BigOperator {
        char,
        limits: Limits::Auto,
        variant: Some("main"),
        oval: None,
    }
}

/// A big operator with its scripts beside it (`\int`); `ams`: from the AMS fonts.
pub const fn integral(char: char, ams: bool) -> Structure {
    Structure::BigOperator {
        char,
        limits: Limits::Adjacent,
        variant: if ams { Some("ams") } else { None },
        oval: None,
    }
}

/// The style keys for what follows or for the argument, in a mode.
pub const fn style(mode: Option<Mode>, set: &'static [(&'static str, &'static str)]) -> Structure {
    Structure::Style {
        mode,
        set,
        alphabet: None,
    }
}

/// A math alphabet: its style keys, the family it selects, the styles written back as it.
pub const fn alphabet(
    mode: Option<Mode>,
    set: &'static [(&'static str, &'static str)],
    family: Family,
    written: &'static [&'static str],
) -> Structure {
    Structure::Style {
        mode,
        set,
        alphabet: Some(Alphabet { family, written }),
    }
}

/// A math alphabet (`\mathgroup`): the family role it selects, and the styles of an atom (its variant, or variant
/// and variant style, joined by `-`) that are written back as this command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alphabet {
    pub family: Family,
    pub written: &'static [&'static str],
}

/// The family roles of a font profile a math alphabet selects (`bm`: bold italic, bm.sty's bold math italic).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Rm,
    Mi,
    Cal,
    Bb,
    Scr,
    Bf,
    Sf,
    Tt,
    It,
    Frak,
    Bm,
}

/// unicode-math's alphabet: how each kind of character is drawn; other characters stay as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnicodeAlphabet {
    pub latin_upper: Face,
    pub latin_lower: Face,
    pub greek_upper: Face,
    pub greek_lower: Face,
    pub digit: Face,
}

impl UnicodeAlphabet {
    /// How a character is drawn; None for a character of no kind here.
    pub fn face(&self, ch: char) -> Option<Face> {
        Some(match ch {
            'A'..='Z' => self.latin_upper,
            'a'..='z' => self.latin_lower,
            '0'..='9' => self.digit,
            '\u{391}'..='\u{3a9}' | '\u{3f4}' => self.greek_upper,
            '\u{3b1}'..='\u{3c9}'
            | '\u{3d1}'
            | '\u{3d5}'
            | '\u{3d6}'
            | '\u{3f0}'
            | '\u{3f1}'
            | '\u{3f5}' => self.greek_lower,
            _ => return None,
        })
    }
}

/// How a kind of character of a unicode-math alphabet is drawn: its letter, and in bold symbols (bm) or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub letter: Letter,
    pub bold: bool,
}

/// The letter a unicode-math alphabet draws for a character, with the profile's fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letter {
    /// the math letter it is without the alphabet
    Kept,
    /// in the family of a math alphabet (`\mathrm` ...)
    Alphabet(Family),
    /// bbm.sty's double-struck letter (`\mathbbm`), else `\mathbb`'s
    Bbm,
    /// the symbol of a package for the same character (upgreek's upright Greek)
    Symbol(Package),
}

/// A math style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathStyle {
    Display,
    Text,
    Script,
    ScriptScript,
}

/// How an over or under arrow is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverPicture {
    /// plain.tex's brace (`\overbrace`)
    Brace,
    /// amsmath's arrow fill over or under the body (`\overrightarrow`)
    Arrow(ArrowFill),
    /// not drawn: its body alone
    None,
}

/// amsmath's arrow fill: the left piece, the repeated piece and the right piece (`\mapstochar\relbar`).
pub type ArrowFill = [FillPiece; 3];

/// amsmath's and mathtools' arrow fills (`\rightarrowfill@` ...).
pub mod fills {
    use super::{ArrowFill, FillPiece, FillPiece::Group, FillPiece::One};

    /// amsmath's \relbar and \Relbar
    const BAR: FillPiece = FillPiece::Bar { double: false };
    const BAR2: FillPiece = FillPiece::Bar { double: true };

    pub const RIGHT: ArrowFill = [BAR, BAR, One("\\rightarrow")];
    pub const LEFT: ArrowFill = [One("\\leftarrow"), BAR, BAR];
    pub const LEFTRIGHT: ArrowFill = [One("\\leftarrow"), BAR, One("\\rightarrow")];
    pub const RIGHT2: ArrowFill = [BAR2, BAR2, One("\\Rightarrow")];
    pub const LEFT2: ArrowFill = [One("\\Leftarrow"), BAR2, BAR2];
    pub const LEFTRIGHT2: ArrowFill = [One("\\Leftarrow"), BAR2, One("\\Rightarrow")];
    pub const RHU: ArrowFill = [BAR, BAR, One("\\rightharpoonup")];
    pub const RHD: ArrowFill = [BAR, BAR, One("\\rightharpoondown")];
    pub const LHU: ArrowFill = [One("\\leftharpoonup"), BAR, BAR];
    pub const LHD: ArrowFill = [One("\\leftharpoondown"), BAR, BAR];
    pub const LONGRIGHT: ArrowFill = [BAR, BAR, One("\\longrightarrow")];
    pub const LONGLEFT: ArrowFill = [One("\\longleftarrow"), BAR, BAR];
    pub const HOOKLEFT: ArrowFill = [
        One("\\leftarrow"),
        BAR,
        Group(&[BAR, One("\\joinrel"), One("\\rhook")]),
    ];
    pub const HOOKRIGHT: ArrowFill = [
        Group(&[One("\\lhook"), One("\\joinrel"), BAR]),
        BAR,
        One("\\rightarrow"),
    ];
    pub const MAPSTO: ArrowFill = [Group(&[One("\\mapstochar"), BAR]), BAR, One("\\rightarrow")];
    pub const EQUAL: ArrowFill = [BAR2, BAR2, BAR2];
    pub const LONGLEFTRIGHT2: ArrowFill = [One("\\Longleftarrow"), BAR2, One("\\Longrightarrow")];
    pub const LONGLEFTRIGHT: ArrowFill = [One("\\longleftarrow"), BAR, One("\\longrightarrow")];
    pub const LONGLEFT2: ArrowFill = [One("\\Longleftarrow"), BAR2, BAR2];
    pub const LONGRIGHT2: ArrowFill = [BAR2, BAR2, One("\\Longrightarrow")];
    pub const TWOHEADRIGHT: ArrowFill = [BAR, BAR, One("\\twoheadrightarrow")];
    pub const TWOHEADLEFT: ArrowFill = [One("\\twoheadleftarrow"), BAR, BAR];
}

/// An arrow with labels: its `\ext@arrow` kerns (mu) and fill, no control spaces.
pub const fn ext_arrow(kerns: [i64; 4], fill: ArrowFill) -> ExtArrows {
    ExtArrows::One(ExtArrow {
        kerns,
        fill,
        space: LabelSpace::None,
    })
}

/// A piece of an arrow fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillPiece {
    /// amsmath's \relbar (`\mathrel{\smash-}`); `double`: \Relbar (`\mathrel=`)
    Bar { double: bool },
    /// a recorded symbol (`\rightarrow`, `\joinrel`)
    One(&'static str),
    /// a braced group of pieces
    Group(&'static [FillPiece]),
}

/// amsmath's `\ext@arrow` arguments: the kerns of the labels in mu (above: left, right; below: left, right), the
/// fill, and where mathtools passes the labels a control space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtArrow {
    pub kerns: [i64; 4],
    pub fill: ArrowFill,
    pub space: LabelSpace,
}

/// The arrows of an arrow with labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtArrows {
    One(ExtArrow),
    /// mathtools' harpoon pairs: the upper and the lower arrow
    Pair(ExtArrow, ExtArrow),
    /// not drawn: its body alone
    None,
}

/// Where mathtools passes the labels a control space: before, after or on both sides of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelSpace {
    None,
    Pre,
    Post,
    Both,
}

/// amsmath's dots commands, before they look at the next token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dots {
    /// `\dots`: chosen by the next token
    Auto,
    /// `\dotsc`
    Commas,
    /// `\dotso`
    Other,
    /// `\cdots`, `\dotsb`, `\dotsm`
    Centered,
    /// `\dotsi`
    Integrals,
}

/// The rules at the start of a table row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableRule {
    /// `\hline`, arydshln's `\hdashline` (`dashed`)
    Full { dashed: bool },
    /// `\cline`, arydshln's `\cdashline` (`dashed`)
    Columns { dashed: bool },
    /// booktabs' `\toprule`, `\midrule`, `\bottomrule`, `\specialrule`, `\addlinespace`
    Booktabs(Booktabs),
    /// booktabs' `\cmidrule`
    CMid,
    /// booktabs' `\morecmidrules`
    MoreCMid,
}

/// booktabs' full-width rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Booktabs {
    Top,
    Mid,
    Bottom,
    Special,
    AddSpace,
}

/// Where the scripts of an operator go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limits {
    Auto,
    Adjacent,
    OverUnder,
}

/// The forms of a fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fraction {
    /// `\frac{a}{b}`: the bar, delimiters, a math style
    Command {
        bar: bool,
        delims: Option<(&'static str, &'static str)>,
        style: Option<&'static str>,
    },
    /// `\cfrac[l|r]{a}{b}`
    Continued,
    /// `a \over b`: the bar, delimiters; `genfrac`: amsmath sets it with `\genfrac` (`\brace`, `\brack`)
    Infix {
        bar: bool,
        delims: Option<(&'static str, &'static str)>,
        genfrac: bool,
    },
    /// `a \overwithdelims() b`
    InfixDelims { bar: bool },
    /// `a \above 1pt b`, `a \abovewithdelims() 1pt b` (`delims`)
    Above { delims: bool },
    /// `\genfrac{left}{right}{thickness}{style}{a}{b}`
    General,
    /// a partial derivative (`\pdiff{f}{x}`)
    Partial,
}

/// The forms of a space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// its width from the command (`\quad`)
    Named,
    /// one of TeX's math skips (`\,` `\:` `\;` `\!`): in an operator name kept as recorded
    Muskip,
    /// `\nobreak`: no space, a penalty against a line break
    NoBreak,
    /// its width from the argument (`\hspace{1em}`); `mu`: in math units (`\mkern`)
    Value { mu: bool },
    /// amsmath's `\leftroot{n}`, `\uproot{n}` (`up`)
    Root { up: bool },
}

/// The forms of a stack of a base and labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stack {
    /// `\overset{a}{x}`
    Over,
    /// `\underset{a}{x}`
    Under,
    /// `\overunderset{a}{b}{x}`
    Both,
    /// `\stackrel[b]{a}{x}`: the class of the result
    Class(&'static str),
}

/// What a text accent gives for a letter it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentFallback {
    /// this text
    Text(&'static str),
    /// this text before the letter
    Before(&'static str),
}

/// An environment: how its rows are set, what its cells hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Environment {
    pub rows: Rows,
    /// the mode of the cells (tabular: text)
    pub cells: Mode,
    /// only the whole formula: the rest of the input is its body (amsmath's display alignments, `math`, `center`)
    pub root_only: bool,
    /// the rows are display lines (amsmath's display environments)
    pub display_lines: bool,
}

/// How an environment sets its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rows {
    /// one cell, no rows: `math`, `displaymath` (`display`); `center` (a text environment, centered)
    One { center: bool, display: bool },
    /// one centered column: `equation` (`display`); `subequations` (only numbers: its content laid out as it stands)
    Equation { display: bool },
    /// the first line left, the last right, the others centered: `multline`
    Multline,
    /// right and left column, inside another display: `split`
    Split,
    /// centered lines: `gather`, inside another formula `gathered`
    Gather { inner: bool },
    /// pairs of right and left columns: `align`, `alignat`, `flalign` (full width); inside a formula `aligned`,
    /// `alignedat`; `columns`: the number of pairs is given, no space between them (`alignat`, `alignedat`)
    Align {
        inner: bool,
        full_width: bool,
        columns: bool,
    },
    /// right, center and left column: `eqnarray`
    Eqnarray,
    /// a matrix between delimiters (`.` none); None: `smallmatrix` (script size, small gaps); `starred`:
    /// mathtools' form with the column alignment as its argument
    Matrix {
        delims: Option<(&'static str, &'static str)>,
        starred: bool,
    },

    /// left-aligned columns after a brace: on the left, or on the right; in display style; the second column text
    Cases {
        right: bool,
        display: bool,
        text_column: bool,
    },
    /// one script-size column: `subarray`
    Subarray,
    /// the columns of the column specification: `array`, `tabular`
    Array,
}

/// An environment of math cells, no display lines, not only the whole formula; the builders below change that.
pub const fn rows(rows: Rows) -> Environment {
    Environment {
        rows,
        cells: Mode::Math,
        root_only: false,
        display_lines: false,
    }
}

impl Environment {
    /// Whether the second column is text (mathtools' `cases*` family).
    pub fn text_column(&self) -> bool {
        matches!(
            self.rows,
            Rows::Cases {
                text_column: true,
                ..
            }
        )
    }

    /// The same environment, standing only for the whole formula.
    pub const fn root(mut self) -> Environment {
        self.root_only = true;
        self
    }

    /// The same environment, its rows display lines.
    pub const fn lines(mut self) -> Environment {
        self.display_lines = true;
        self
    }

    /// The same environment with text cells.
    pub const fn text(mut self) -> Environment {
        self.cells = Mode::Text;
        self
    }
}
