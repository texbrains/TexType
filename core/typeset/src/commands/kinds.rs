//! The kinds of entries that are more than a symbol, with their parameters. What each kind does is in parse/ (and,
//! for now by name, in layout/).

use super::Mode;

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
