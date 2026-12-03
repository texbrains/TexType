//! User spacing adjustments: how far scripts, fractions, limits, radicals, operators and arrays stand from what they
//! belong to, as a percentage of what LaTeX does (100 = LaTeX exactly). Each adjustment scales the TeX parameters that
//! place that part, so every construct built from them follows.

use std::collections::HashMap;

/// One adjustment: which TeX values it scales.
pub struct SpacingDefinition {
    pub key: &'static str,
    pub group: &'static str,
    /// \fontdimen numbers of the symbol font (family 2) it scales
    pub sy: &'static [i64],
    /// \fontdimen numbers of the extension font (family 3) it scales
    pub ex: &'static [i64],
    pub min: i64,
    pub max: i64,
}

const fn def(
    key: &'static str,
    group: &'static str,
    sy: &'static [i64],
    ex: &'static [i64],
    min: i64,
    max: i64,
) -> SpacingDefinition {
    SpacingDefinition {
        key,
        group,
        sy,
        ex,
        min,
        max,
    }
}

pub const SPACING_DEFINITIONS: &[SpacingDefinition] = &[
    // superscripts: sup1, sup2, sup3 (raise in display, text, cramped styles)
    def("supRaise", "scripts", &[13, 14, 15], &[], 0, 250),
    // subscripts: sub1, sub2 (drop alone, with a superscript)
    def("subDrop", "scripts", &[16, 17], &[], 0, 250),
    // sup_drop, sub_drop: scripts of a tall nucleus hang from its top and bottom
    def("scriptAttach", "scripts", &[18, 19], &[], 0, 250),
    // \scriptspace: the space after a script
    def("scriptSpace", "scripts", &[], &[], 0, 400),
    // num1, num2, num3: numerators (display, text, \atop)
    def("numRaise", "fractions", &[8, 9, 10], &[], 0, 250),
    // denom1, denom2: denominators
    def("denomDrop", "fractions", &[11, 12], &[], 0, 250),
    // default_rule_thickness: fraction bars, radical and over/underlines, and the gaps measured by it
    def("ruleThickness", "fractions", &[], &[8], 25, 300),
    // the clearance between a radical's content and its overbar
    def("radicalGap", "fractions", &[], &[], 0, 300),
    // big_op_spacing1, 2: least gap between a large operator and its limits
    def("limitsGap", "limits", &[], &[9, 10], 0, 300),
    // big_op_spacing3, 4: least distance of the limits' baselines from the operator
    def("limitsDistance", "limits", &[], &[11, 12], 0, 300),
    // big_op_spacing5: extra space above and below the limits
    def("limitsPadding", "limits", &[], &[13], 0, 400),
    // \delimiterfactor: how much of the content \left and \right cover
    def("delimiterSize", "limits", &[], &[], 50, 130),
    // \thinmuskip (operators, punctuation), \medmuskip (binary operators), \thickmuskip (relations)
    def("thinSpace", "spaces", &[], &[], 0, 400),
    def("medSpace", "spaces", &[], &[], 0, 400),
    def("thickSpace", "spaces", &[], &[], 0, 400),
    // \arraycolsep (matrices, arrays, cases), \arraystretch, \jot (aligned, gathered)
    def("arrayColSep", "arrays", &[], &[], 0, 400),
    def("arrayRowSep", "arrays", &[], &[], 50, 300),
    def("alignRowSep", "arrays", &[], &[], 0, 500),
];

/// Percentages by key; a missing key is 100.
pub type Spacing = HashMap<String, f64>;

/// The percentage of an adjustment, within its range (100 when unset or invalid).
pub fn spacing_percent(spacing: Option<&Spacing>, key: &str) -> i64 {
    let Some(d) = SPACING_DEFINITIONS.iter().find(|d| d.key == key) else {
        return 100;
    };
    match spacing.and_then(|s| s.get(key)) {
        Some(v) if v.is_finite() => crate::arith::js_round(*v).clamp(d.min, d.max),
        _ => 100,
    }
}

/// Per-mille factors of the font parameters: family 2 and family 3 \fontdimen number -> factor.
pub fn spacing_param_scales(spacing: Option<&Spacing>) -> (HashMap<i64, i64>, HashMap<i64, i64>) {
    let (mut sy, mut ex) = (HashMap::new(), HashMap::new());
    for d in SPACING_DEFINITIONS {
        let p = spacing_percent(spacing, d.key);
        if p == 100 {
            continue;
        }
        for &k in d.sy {
            sy.insert(k, p * 10);
        }
        for &k in d.ex {
            ex.insert(k, p * 10);
        }
    }
    (sy, ex)
}

/// `v` (sp) times `permille`/1000, rounded to sp; exact integers, so every computer gets the same.
pub fn scale_permille(v: i64, permille: i64) -> i64 {
    if permille == 1000 {
        return v;
    }
    let r = crate::arith::js_round((v.abs() * permille) as f64 / 1000.0);
    if v < 0 {
        -r
    } else {
        r
    }
}
