//! Where the rows stand (MathEditor.module.css, rowHeight.ts): rows stacked from the top of the area, each over a
//! hairline, at least as tall as its base height, the formula centred in its height and placed left, centred or
//! right between the insets. Rows with explicit alignment points (alignmentLayout.ts) line them up as TeX's align
//! does: each column as wide as its widest row, the pairs of columns 2 em apart, the group placed by the alignment;
//! what stands after a marker moves right by the room its column needs. Logical pixels from the area's top left.

use super::Rows;

/// The formula's size at zoom 1 (BASE_FORMULA_FONT_SIZE).
const BASE_FONT_PX: f64 = 54.0;
/// LaTeX's 10pt in sp: a formula's font size is the size of its 10pt.
const TEN_PT: f64 = 10.0 * 65536.0;
/// Room above the first row and below the last.
pub const PAD_TOP: f64 = 6.0;
pub const PAD_BOTTOM: f64 = 26.0;
/// The hairline under each row.
pub const RULE: f64 = 1.0;
/// Formulas a row is made taller for (tallFormulaPattern).
const TALL: &[&str] = &[
    "\\frac",
    "\\dfrac",
    "\\tfrac",
    "\\sqrt",
    "\\sum",
    "\\prod",
    "\\int",
    "\\iint",
    "\\iiint",
    "\\oint",
    "\\oiint",
    "\\oiiint",
    "\\lim",
    "\\begin",
    "\\overset",
    "\\underset",
    "\\overline",
    "\\underline",
];

/// How the rows place their formulas (FormulaAlignment).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Alignment {
    Left,
    #[default]
    Center,
    Right,
}

/// The rows' sizes: the area's width, the zoom, the insets left and right of the formulas and above and below them,
/// the alignment, the screen's device pixels per logical pixel.
#[derive(Debug, Clone, Copy)]
pub struct Metrics {
    pub width: f64,
    pub zoom: f64,
    pub inset_left: f64,
    pub inset_right: f64,
    pub row_inset: f64,
    pub alignment: Alignment,
    pub device_pixel_ratio: f64,
}

impl Default for Metrics {
    fn default() -> Self {
        Metrics {
            width: 600.0,
            zoom: 0.6,
            inset_left: 34.0,
            inset_right: 34.0,
            row_inset: 5.0,
            alignment: Alignment::Center,
            device_pixel_ratio: 1.0,
        }
    }
}

impl Metrics {
    /// The formulas' font size, px.
    pub fn font_px(&self) -> f64 {
        BASE_FONT_PX * self.zoom
    }
}

/// How far a formula's drawing reaches from its reference point, px.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Extent {
    pub left: f64,
    pub right: f64,
    pub ascent: f64,
    pub descent: f64,
}

/// A row: its top and height (the hairline below it not included), its formula's reference point and extent, and
/// how far what stands after each alignment marker moves right (px from the reference point: the marker's x as laid
/// out, and the move from there on).
#[derive(Debug, Clone, PartialEq)]
pub struct RowFrame {
    pub top: f64,
    pub height: f64,
    pub x: f64,
    pub baseline: f64,
    pub extent: Extent,
    pub shifts: Vec<(f64, f64)>,
}

impl RowFrame {
    /// The row's bottom, its hairline included.
    pub fn bottom(&self) -> f64 {
        self.top + self.height + RULE
    }

    /// Where something at `x` of the formula as laid out is drawn (`end`: the right edge of something, which stays
    /// with what stands before a marker at that x).
    pub fn shifted(&self, x: f64, end: bool) -> f64 {
        let moved = self
            .shifts
            .iter()
            .rev()
            .find(|&&(m, _)| if end { m < x } else { m <= x });
        x + moved.map_or(0.0, |&(_, by)| by)
    }

    /// The x of the formula as laid out that a drawn x means (in the room a column adds: its marker).
    pub fn unshifted(&self, x: f64) -> f64 {
        for (k, &(m, by)) in self.shifts.iter().enumerate().rev() {
            if x >= m + by {
                return x - by;
            }
            let before = if k == 0 { 0.0 } else { self.shifts[k - 1].1 };
            if x >= m + before {
                return m;
            }
        }
        x
    }
}

/// A row's height at least (formulaRowHeightMetrics).
fn base_height(latex: &str, m: &Metrics) -> f64 {
    let font = m.font_px();
    let tall = latex.contains(['_', '^'])
        || TALL.iter().any(|c| {
            latex.match_indices(c).any(|(i, _)| {
                !latex[i + c.len()..]
                    .starts_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '_')
            })
        });
    let padding = m.row_inset.round().clamp(0.0, 24.0) * 2.0;
    let content = if tall {
        (font * 1.34).max(20.0)
    } else {
        (font * 1.12).max(22.0)
    };
    (content + padding).max(if tall { 36.0 } else { 30.0 })
}

impl Rows {
    /// The formulas' px per sp.
    pub fn px_per_sp(&self) -> f64 {
        self.metrics.font_px() / TEN_PT
    }

    /// Set the zoom: every formula laid out again at its size.
    pub fn set_zoom(&mut self, zoom: f64) {
        self.metrics.zoom = zoom;
        self.settings.options.font_size_px = self.metrics.font_px();
        self.apply_settings();
    }

    /// The drawn box of a row's formula: room for every caret and marker.
    pub fn extent(&self, row: usize) -> Extent {
        let model = &self.rows[row].editor.model;
        let px = self.px_per_sp();
        let g = model.geometry.as_ref().expect("laid out");
        let v = model.view.as_ref().expect("laid out");
        Extent {
            left: v.left,
            right: v.right.max((g.width + g.right) * px),
            ascent: v.ascent.max(g.height * px),
            descent: v.descent.max(g.depth * px),
        }
    }

    /// Every row's frame.
    pub fn frames(&self) -> Vec<RowFrame> {
        let m = &self.metrics;
        let mut top = PAD_TOP;
        let mut frames = (0..self.rows.len())
            .map(|i| {
                let extent = self.extent(i);
                let tall = extent.ascent + extent.descent;
                let padding = m.row_inset.round().clamp(0.0, 24.0) * 2.0;
                let latex = self.rows[i].editor.model.latex();
                let height = base_height(&latex, m).max(tall + padding).ceil();
                let (x0, x1) = (m.inset_left, m.width - m.inset_right);
                let w = extent.left + extent.right;
                let left = match m.alignment {
                    Alignment::Left => x0,
                    Alignment::Center => x0 + ((x1 - x0 - w) / 2.0).max(0.0),
                    Alignment::Right => (x1 - w).max(x0),
                };
                let frame = RowFrame {
                    top,
                    height,
                    x: left + extent.left,
                    baseline: top + (height - tall) / 2.0 + extent.ascent,
                    extent,
                    shifts: Vec::new(),
                };
                top = frame.bottom();
                frame
            })
            .collect::<Vec<_>>();
        self.align_columns(&mut frames);
        frames
    }

    /// The rows with alignment markers lined up on them (refreshExplicitAlignmentLayout).
    fn align_columns(&self, frames: &mut [RowFrame]) {
        let m = &self.metrics;
        let px = self.px_per_sp();
        // each marked row's markers, px from its formula's left edge, and its segments' widths
        let marked: Vec<(usize, Vec<f64>, Vec<f64>)> = frames
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                let markers = &self.rows[i].editor.model.align_markers;
                if markers.is_empty() {
                    return None;
                }
                let offsets: Vec<f64> = markers.iter().map(|x| f.extent.left + x * px).collect();
                let mut segments: Vec<f64> = offsets
                    .iter()
                    .enumerate()
                    .map(|(k, &o)| (o - if k == 0 { 0.0 } else { offsets[k - 1] }).max(0.0))
                    .collect();
                let width = f.extent.left + f.extent.right;
                segments.push((width - offsets.last().expect("a marker")).max(0.0));
                Some((i, offsets, segments))
            })
            .collect();
        let Some(most) = marked.iter().map(|(_, o, _)| o.len()).max() else {
            return;
        };
        let columns: Vec<f64> = (0..=most)
            .map(|c| {
                marked
                    .iter()
                    .map(|(_, _, s)| s.get(c).copied().unwrap_or(0.0))
                    .fold(0.0, f64::max)
            })
            .collect();
        // TeX's align pairs columns right/left; consecutive pairs are 2 em apart
        let pair_gap = 2.0 * m.font_px();
        let aligned = columns.iter().sum::<f64>() + pair_gap * (most / 2) as f64;
        let host = m.width - m.inset_left - m.inset_right;
        let group_start = match m.alignment {
            Alignment::Left => 0.0,
            Alignment::Center => ((host - aligned) / 2.0).max(0.0),
            Alignment::Right => (host - aligned).max(0.0),
        };
        for (i, offsets, segments) in marked {
            let f = &mut frames[i];
            let field_offset = (group_start + columns[0] - segments[0]).max(0.0);
            f.x = m.inset_left + field_offset + f.extent.left;
            let mut by = 0.0;
            f.shifts = offsets
                .iter()
                .enumerate()
                .map(|(k, &o)| {
                    if k > 0 {
                        by += (columns[k] - segments[k]).max(0.0);
                        if k % 2 == 1 {
                            by += pair_gap;
                        }
                    }
                    (o - f.extent.left, by)
                })
                .collect();
        }
    }

    /// The rows' whole height, the room above and below them included.
    pub fn height(&self, frames: &[RowFrame]) -> f64 {
        frames.last().map_or(PAD_TOP, RowFrame::bottom) + PAD_BOTTOM
    }

    /// The row a point means (AxMath): the first whose bottom is at or below it; none below the last row.
    pub fn row_at(frames: &[RowFrame], y: f64) -> Option<usize> {
        let i = frames.partition_point(|f| f.bottom() < y);
        (i < frames.len()).then_some(i)
    }

    /// Where a row's formula stands, for its hit test.
    pub fn pointer_frame(&self, frames: &[RowFrame], row: usize) -> crate::pointer::Frame {
        let f = &frames[row];
        crate::pointer::Frame {
            left: f.x,
            baseline_top: f.baseline,
            px_per_sp: self.px_per_sp(),
            band_top: f.top,
            band_bottom: f.bottom(),
            scale: self.metrics.device_pixel_ratio,
            font_px: self.metrics.font_px(),
        }
    }
}
