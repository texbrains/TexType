//! LaTeX's math setup: font families and parameter values for \documentclass{article} (10pt) with amsmath, amssymb
//! and mathrsfs, and the cache of loaded fonts.

use crate::arith::decimal_to_scaled;
use crate::math_subroutines::MathEnv;
use crate::nodes::GlueSpec;
use crate::tfm::{Font, TexFont, TfmData};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const PT: i64 = 65536;

/// LaTeX defaults (latex.ltx / fontmath.ltx).
#[derive(Clone, Copy)]
pub struct LatexParams {
    pub null_delimiter_space: i64,
    pub script_space: i64,
    pub delimiter_factor: i64,
    pub delimiter_shortfall: i64,
    pub thin_mu_skip: GlueSpec,
    pub med_mu_skip: GlueSpec,
    pub thick_mu_skip: GlueSpec,
    pub bin_op_penalty: i64,
    pub rel_penalty: i64,
}

pub fn latex_params() -> LatexParams {
    LatexParams {
        null_delimiter_space: decimal_to_scaled("1.2"),
        script_space: decimal_to_scaled("0.5"),
        delimiter_factor: 901,
        delimiter_shortfall: 5 * PT,
        thin_mu_skip: GlueSpec {
            width: 3 * PT,
            stretch: 0,
            stretch_order: 0,
            shrink: 0,
            shrink_order: 0,
        },
        med_mu_skip: GlueSpec {
            width: 4 * PT,
            stretch: 2 * PT,
            stretch_order: 0,
            shrink: 4 * PT,
            shrink_order: 0,
        },
        thick_mu_skip: GlueSpec {
            width: 5 * PT,
            stretch: 5 * PT,
            stretch_order: 0,
            shrink: 0,
            shrink_order: 0,
        },
        bin_op_penalty: 700,
        rel_penalty: 500,
    }
}

/// \skewchar settings from LaTeX's font family declarations.
pub fn skew_char_for(name: &str) -> i64 {
    let digits_after = |prefix: &str| {
        name.strip_prefix(prefix)
            .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
    };
    if digits_after("cmmi") || digits_after("cmmib") {
        return 0o177;
    }
    if digits_after("cmsy") || digits_after("cmbsy") {
        return 0o60;
    }
    -1
}

/// What a font profile's LaTeX setup changes in its fonts (generated data, docs/SOURCES.md).
#[derive(Default, Clone, serde::Deserialize)]
pub struct FontSetup {
    /// \skewchar of each font (by TFM name)
    #[serde(default)]
    pub skewchar: HashMap<String, i64>,
    /// \fontdimen values a package assigned, by \fontname ("ntx-Regular-tlf-ot1 at 7.3pt"): number -> sp
    #[serde(default)]
    pub params: HashMap<String, HashMap<String, i64>>,
}

/// Splits a \fontname result such as "cmex7 at 5.0pt" into the name and the size (sp), if any.
fn parse_fontname(spec: &str) -> Option<(&str, Option<i64>)> {
    match spec.split_once(" at ") {
        Some((name, size)) => {
            let size = size.strip_suffix("pt")?;
            if name.contains(char::is_whitespace)
                || size.is_empty()
                || !size.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            {
                return None;
            }
            Some((name, Some(decimal_to_scaled(size))))
        }
        None if !spec.is_empty() && !spec.contains(char::is_whitespace) => Some((spec, None)),
        None => None,
    }
}

pub struct FontCache {
    tfm: Rc<HashMap<String, TfmData>>,
    setup: FontSetup,
    fonts: RefCell<HashMap<String, Font>>,
    /// setup.params by font name and size in sp
    params: HashMap<String, HashMap<String, i64>>,
}

impl FontCache {
    pub fn new(tfm: Rc<HashMap<String, TfmData>>, setup: FontSetup) -> Self {
        let mut params = HashMap::new();
        for (spec, dims) in &setup.params {
            if let Some((name, size)) = parse_fontname(spec) {
                let Some(data) = tfm.get(name) else { continue };
                let size = size.unwrap_or_else(|| TexFont::new(data, None).size);
                params.insert(format!("{name}@{size}"), dims.clone());
            }
        }
        FontCache {
            tfm,
            setup,
            fonts: RefCell::new(HashMap::new()),
            params,
        }
    }

    pub fn tfm(&self, name: &str) -> Option<&TfmData> {
        self.tfm.get(name)
    }

    /// Font `name` at `size` sp (None = design size). Same name and size = same font.
    pub fn get(&self, name: &str, size: Option<i64>) -> Result<Font, String> {
        let data = self
            .tfm
            .get(name)
            .ok_or_else(|| format!("no metrics for the font {name}"))?;
        // the size TexFont::new gives it: the design size unless one is asked for (tex.web 568)
        let key = format!(
            "{name}@{}",
            size.unwrap_or(crate::arith::div(data.design_size, 16))
        );
        if let Some(f) = self.fonts.borrow().get(&key) {
            return Ok(f.clone());
        }
        let mut f = TexFont::new(data, size);
        f.skew_char = self
            .setup
            .skewchar
            .get(name)
            .copied()
            .unwrap_or_else(|| skew_char_for(name));
        if let Some(dims) = self.params.get(&key) {
            for (k, v) in dims {
                if let Ok(k) = k.parse::<usize>() {
                    if f.params.len() <= k {
                        f.params.resize(k + 1, 0);
                    }
                    f.params[k] = *v;
                }
            }
        }
        let f = Rc::new(f);
        self.fonts.borrow_mut().insert(key, f.clone());
        Ok(f)
    }

    /// The font of a \fontname result such as "cmex7 at 5.0pt" (None for nullfont).
    pub fn by_fontname(&self, spec: &str) -> Result<Option<Font>, String> {
        if spec == "nullfont" {
            return Ok(None);
        }
        let (name, size) = parse_fontname(spec).ok_or_else(|| format!("bad font name {spec}"))?;
        self.get(name, size).map(Some)
    }
}

/// family -> [text, script, scriptscript]
pub type FamilyTable = HashMap<i64, [Option<Font>; 3]>;

/// The families LaTeX sets up at 10pt (as reported by \fontname).
pub fn standard_families(cache: &FontCache) -> Result<FamilyTable, String> {
    let mut t = FamilyTable::new();
    for (fam, a, b, c) in [
        (0, "cmr10", "cmr7", "cmr5"),
        (1, "cmmi10", "cmmi7", "cmmi5"),
        (2, "cmsy10", "cmsy7", "cmsy5"),
        (3, "cmex10", "cmex7", "cmex7 at 5.0pt"),
        (4, "msam10", "msam7", "msam5"),
        (5, "msbm10", "msbm7", "msbm5"),
        (6, "rsfs10", "rsfs7", "rsfs5"),
    ] {
        t.insert(
            fam,
            [
                cache.by_fontname(a)?,
                cache.by_fontname(b)?,
                cache.by_fontname(c)?,
            ],
        );
    }
    Ok(t)
}

/// A math environment over a family table with LaTeX's parameters.
pub fn make_env(fams: FamilyTable, params: LatexParams) -> MathEnv {
    MathEnv {
        fam_fnt: Box::new(move |fam, size| {
            fams.get(&fam)
                .and_then(|row| row.get((size / 16) as usize).cloned().flatten())
        }),
        null_delimiter_space: params.null_delimiter_space,
        script_space: params.script_space,
        delimiter_factor: params.delimiter_factor,
        delimiter_shortfall: params.delimiter_shortfall,
        thin_mu_skip: params.thin_mu_skip,
        med_mu_skip: params.med_mu_skip,
        thick_mu_skip: params.thick_mu_skip,
        bin_op_penalty: params.bin_op_penalty,
        rel_penalty: params.rel_penalty,
        char_warning: None,
        editor_bin_spacing: false,
        atom_scales: RefCell::new(None),
        sy_scale: HashMap::new(),
        ex_scale: HashMap::new(),
        radical_gap: None,
    }
}
