//! The kinds of entries that are more than a symbol, with their parameters. What each kind does is in parse/ (and,
//! for now by name, in layout/).

use super::{Class, Mode};

/// A command with arguments, or one that changes the style or mode: one of a closed set of kinds. The parser
/// builds each kind's atom in parse/kinds; the parameters here are those the parser reads (the layout still
/// reads the command name).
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
    /// a big operator of one character (`\sum`, `\int`)
    BigOperator {
        char: char,
        limits: Limits,
        variant: Option<&'static str>,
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
    /// the style for what follows or for the argument: in a mode, these style keys set
    Style {
        mode: Option<Mode>,
        set: &'static [(&'static str, &'static str)],
    },
    /// a font size (1 `\tiny` to 10 `\Huge`)
    Size(u8),
    /// a text font key from the argument (`\fontseries`), or its default
    FontSetting {
        key: &'static str,
        default: &'static str,
    },
    /// the argument in bold symbols (`\boldsymbol`, `\bm`)
    Bold,
    /// `\color`, `\textcolor`
    Color,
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
    /// (`\framebox`)
    TextBox {
        options: bool,
    },
    /// `\displaystyle` ...: the rest of the group
    MathStyle,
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
    /// a class, id, style or link for the argument; `written`: written back with it
    Annotation {
        written: bool,
    },
    /// `\mathchoice`
    MathChoice,
    /// `\char`, `\unicode`
    CharCode,
    /// `\rule`
    Rule,
    /// `\overline`, `\underline`
    Line,
    Stack(Stack),
    /// an invisible argument whose width, height or depth are smashed
    Phantom {
        width: bool,
        height: bool,
        depth: bool,
    },
    /// `\smash[t|b]{x}`
    Smash,
    /// `\mathstrut`
    Strut,
    /// an overlap aligned `left`, `right` or `center`
    Lap {
        align: &'static str,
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
    /// a stretchy symbol over or under the body, its picture named after the command; the class of the result
    OverArrow {
        under: bool,
        class: Class,
    },
    /// an arrow with labels (`\xrightarrow[below]{above}`), its picture named after the command
    ExtensibleArrow,
    /// mathtools' `\overbracket`, `\underbracket`
    Bracket,
    /// `\the`
    Register,
    /// tensor.sty's `\indices`
    Indices,
    /// tensor.sty's `\tensor`
    Tensor,
    /// `\ce`, and `\pu` (`units`)
    Chemistry {
        units: bool,
    },
    /// mhchem's arrows inside `\ce`
    ChemArrow,
    /// the prescripts' `\llap` inside `\ce`
    ChemLap,
    /// `\displaylines{...}`: rows of one column
    DisplayLines,
    /// a brace group read as written and parsed between `open` and `close`, written back as `\name{group}`
    Wrapper {
        open: &'static str,
        close: &'static str,
    },
    /// `\substack`
    Substack,
    /// `\tag`
    Tag,
    /// `\label`
    Label,
    /// `\notag`, `\nonumber`
    NoTag,
    /// `\intertext`: a line of text between rows
    Intertext,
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
    }
}

/// A big operator with its scripts beside it (`\int`); `ams`: from the AMS fonts.
pub const fn integral(char: char, ams: bool) -> Structure {
    Structure::BigOperator {
        char,
        limits: Limits::Adjacent,
        variant: if ams { Some("ams") } else { None },
    }
}

/// The style keys for what follows or for the argument, in a mode.
pub const fn style(mode: Option<Mode>, set: &'static [(&'static str, &'static str)]) -> Structure {
    Structure::Style { mode, set }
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
    /// `a \over b`: the bar, delimiters
    Infix {
        bar: bool,
        delims: Option<(&'static str, &'static str)>,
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
    /// its width from the argument (`\hspace{1em}`)
    Value,
    /// amsmath's `\leftroot{n}`, `\uproot{n}`
    Root,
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
    /// one cell, no rows: `math`, `displaymath`; `center` (a text environment, centered)
    One { center: bool },
    /// one centered column: `equation`
    Equation,
    /// the first line left, the last right, the others centered: `multline`
    Multline,
    /// right and left column, inside another display: `split`
    Split,
    /// centered lines: `gather`, inside another formula `gathered`
    Gather { inner: bool },
    /// pairs of right and left columns: `align`, `alignat`, `flalign` (full width); inside a formula `aligned`,
    /// `alignedat`
    Align { inner: bool, full_width: bool },
    /// right, center and left column: `eqnarray`
    Eqnarray,
    /// a matrix between delimiters (`.` none); None: `smallmatrix` (script size, small gaps)
    Matrix {
        delims: Option<(&'static str, &'static str)>,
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
