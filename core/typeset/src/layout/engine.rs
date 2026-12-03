//! What a font profile sets up once: the font cache, the families (LaTeX's, the packages' and the outline fonts'),
//! the math parameters of the normal and the bold math version, and the user's spacing adjustments. Ported from the
//! LatexAdapter constructor and createTexLayout (ui/kernel/src/layout/latex-adapter.ts, index.ts).

use super::tables::{fam, Roles, PACKAGE_FAMILIES};
use crate::latex::{latex_params, make_env, FamilyTable, FontCache, FontSetup, LatexParams};
use crate::nodes::GlueSpec;
use crate::render::data::{LayoutData, TextSetup};
use crate::spacing::{scale_permille, spacing_param_scales, spacing_percent, Spacing};
use crate::tfm::{Font, NativeMeasure, PathGlyphSpec, TexFont};
use crate::MathEnv;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// How the app sets up an engine: characters the TeX fonts lack (Chinese in \text) are measured by `measure` in
/// the fallback family; outline fonts for the rare integrals, bbm's alphabet and exam-zh's signs.
pub struct EngineOptions {
    pub measure: NativeMeasure,
    pub rare_integrals: Option<&'static Value>,
    pub double_struck: Option<&'static Value>,
    /// exam-zh's generated signs (the generated table's source)
    pub exam_zh: Option<&'static str>,
}

/// One font profile's layout engine.
pub struct Engine {
    pub data: &'static LayoutData,
    pub cache: FontCache,
    pub fams: FamilyTable,
    bold_fams: FamilyTable,
    pub env: MathEnv,
    /// families of the bold math version for bm's boxes
    pub bold_env: MathEnv,
    pub role: Roles,
    /// NFSS defaults of the profile (\text); `bold` is \bfdefault
    pub text: TextSetup,
    pub text_bold: String,
    /// operators drawn from outlines: command -> character code in fam::PATHS
    pub path_ops: HashMap<String, i64>,
    measure: NativeMeasure,
    /// the CSS family list of the characters the TeX fonts lack (the formula's Chinese font)
    pub fallback_family: RefCell<String>,
    native_fonts: RefCell<HashMap<String, Font>>,
    /// the user's spacing adjustments, per mille: \arraycolsep, \arraystretch, \jot
    pub array_col_sep: i64,
    pub array_row_sep: i64,
    pub align_row_sep: i64,
    spacing_applied: String,
}

fn families_from(
    cache: &FontCache,
    fams: &HashMap<String, Vec<String>>,
) -> Result<FamilyTable, String> {
    let mut t = FamilyTable::new();
    for (f, names) in fams {
        let get = |i: usize| match names.get(i) {
            Some(n) => cache.by_fontname(n),
            None => Ok(None),
        };
        t.insert(
            f.parse().map_err(|_| format!("bad family {f}"))?,
            [get(0)?, get(1)?, get(2)?],
        );
    }
    Ok(t)
}

/// Large operators drawn from outline data (PathFont): each command's text-size glyph at code 2i, its display-size
/// glyph at 2i+1 (the small one's character tag points to the large one).
fn path_font(set: &Value, size: i64) -> TexFont {
    let mut glyphs = Vec::new();
    let mut codes = HashMap::new();
    let upem = set["unitsPerEm"].as_f64().unwrap_or(1000.0);
    for (i, g) in set["glyphs"].as_array().into_iter().flatten().enumerate() {
        let (small, large) = (2 * i as i64, 2 * i as i64 + 1);
        for (code, glyph, larger) in [
            (small, &g["small"], Some(large)),
            (large, &g["large"], None),
        ] {
            glyphs.push(PathGlyphSpec {
                code,
                path: glyph["path"].as_str().unwrap_or("").to_string(),
                advance: glyph["advanceWidth"].as_f64().unwrap_or(0.0),
                height: glyph["height"].as_f64().unwrap_or(0.0),
                depth: glyph["depth"].as_f64().unwrap_or(0.0),
                italic: glyph["italicCorrection"].as_f64().unwrap_or(0.0),
                larger,
            });
        }
        let names =
            std::iter::once(&g["command"]).chain(g["aliases"].as_array().into_iter().flatten());
        for name in names.filter_map(Value::as_str) {
            codes.insert(
                format!("\\{}", name.strip_prefix('\\').unwrap_or(name)),
                small,
            );
        }
    }
    let name = set["name"].as_str().unwrap_or("stix-two-math-integrals");
    TexFont::paths(name, upem, size, &glyphs, codes)
}

/// An alphabet drawn from outline data (PathAlphabet): each glyph at its character's code.
fn path_alphabet(set: &Value, size: i64) -> TexFont {
    let upem = set["unitsPerEm"].as_f64().unwrap_or(1000.0);
    let glyphs: Vec<PathGlyphSpec> = set["glyphs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| PathGlyphSpec {
            code: g["char"]
                .as_str()
                .and_then(|c| c.encode_utf16().next())
                .unwrap_or(0) as i64,
            path: g["path"].as_str().unwrap_or("").to_string(),
            advance: g["advanceWidth"].as_f64().unwrap_or(0.0),
            height: g["height"].as_f64().unwrap_or(0.0),
            depth: g["depth"].as_f64().unwrap_or(0.0),
            italic: 0.0,
            larger: None,
        })
        .collect();
    TexFont::paths(
        "stix-two-math-double-struck",
        upem,
        size,
        &glyphs,
        HashMap::new(),
    )
}

/// exam-zh's four signs at one size: the outlines drawn at the nearest of 10, 7 and 5 pt (ExamZhSignFont).
fn exam_zh_font(source: &str, size: i64) -> TexFont {
    let pt = size as f64 / 65536.0;
    let sizes = [10.0, 7.0, 5.0];
    let index = (0..3).fold(0, |best, i| {
        if (sizes[i] - pt).abs() < (sizes[best] - pt).abs() {
            i
        } else {
            best
        }
    });
    let re = regex::Regex::new(
        r#"size: [0-9.]+, advanceWidth: ([0-9.]+), height: ([0-9.]+), depth: ([0-9.]+), path: "([^"]*)""#,
    )
    .expect("pattern");
    let mut glyphs = Vec::new();
    let mut sign = -1i64;
    let mut seen = 0;
    for line in source.lines() {
        let t = line.trim();
        if [
            "backcong: [",
            "notbackcong: [",
            "backsim: [",
            "notbacksim: [",
        ]
        .contains(&t)
        {
            sign += 1;
            seen = 0;
            continue;
        }
        let Some(c) = re.captures(t) else { continue };
        if seen == index && sign >= 0 {
            let num = |k: usize| c[k].parse::<f64>().unwrap_or(0.0);
            glyphs.push(PathGlyphSpec {
                code: sign,
                path: c[4].to_string(),
                advance: num(1),
                height: num(2),
                depth: num(3),
                italic: 0.0,
                larger: None,
            });
        }
        seen += 1;
    }
    TexFont::paths("exam-zh-signs", 1000.0, size, &glyphs, HashMap::new())
}

/// A copy of a math environment over a family table, with `e`'s parameters.
pub fn env_like(e: &MathEnv, fams: &FamilyTable) -> MathEnv {
    let mut n = make_env(fams.clone(), latex_params());
    n.null_delimiter_space = e.null_delimiter_space;
    n.script_space = e.script_space;
    n.delimiter_factor = e.delimiter_factor;
    n.delimiter_shortfall = e.delimiter_shortfall;
    n.thin_mu_skip = e.thin_mu_skip;
    n.med_mu_skip = e.med_mu_skip;
    n.thick_mu_skip = e.thick_mu_skip;
    n.bin_op_penalty = e.bin_op_penalty;
    n.rel_penalty = e.rel_penalty;
    n.sy_scale = e.sy_scale.clone();
    n.ex_scale = e.ex_scale.clone();
    n.radical_gap = e.radical_gap;
    n
}

impl Engine {
    pub fn new(data: &'static LayoutData, options: EngineOptions) -> Result<Engine, String> {
        let profile = &data.profile;
        let setup = FontSetup {
            skewchar: profile.skewchar.clone(),
            params: profile.params.clone(),
        };
        let cache = FontCache::new(Rc::new(data.tfm.clone()), setup);
        let mut fams = families_from(&cache, &profile.fams)?;
        let role = Roles::from_map(&profile.roles);
        let text = profile.text.clone();
        // \bfdefault: the bold series the profile's text fonts have (Computer Modern's bx)
        let bx = format!("{}/{}/bx/n/{}", text.encoding, text.rm, text.sizes[0]);
        let text_bold = if data.text_fonts.contains_key(&bx) {
            "bx"
        } else {
            "b"
        }
        .to_string();
        // the bold math version: a copy of LaTeX's families before the engine adds its own
        let mut bold_fams = fams.clone();
        match &profile.boldmath {
            Some(bm) => bold_fams.extend(families_from(&cache, bm)?),
            None => {
                // Computer Modern's \boldmath: operators cmbx, letters cmmib, symbols cmbsy (fontmath.ltx)
                for (to, from) in [(role.rm, role.bf), (role.mi, role.bm), (role.sy, role.bmsy)] {
                    if let Some(row) = fams.get(&from).cloned() {
                        bold_fams.insert(to, row);
                    }
                }
            }
        }
        let mut path_ops = HashMap::new();
        if let Some(set) = options.rare_integrals {
            // text, script and scriptscript sizes, as for the TeX fonts
            let sizes = [10, 7, 5].map(|pt| Rc::new(path_font(set, pt * 65536)));
            if let crate::tfm::FontKind::Path(p) = &sizes[0].kind {
                // LaTeX's own definitions (amsmath, esint) take precedence
                for (cmd, code) in &p.codes {
                    if !data.templates.contains_key(cmd) {
                        path_ops.insert(cmd.clone(), *code);
                    }
                }
            }
            fams.insert(fam::PATHS, sizes.map(Some));
        }
        if let Some(src) = options.exam_zh {
            fams.insert(
                fam::EXAMZH,
                [10, 7, 5].map(|pt| Some(Rc::new(exam_zh_font(src, pt * 65536)))),
            );
        }
        if let Some(set) = options.double_struck {
            fams.insert(
                fam::BBM,
                [10, 7, 5].map(|pt| Some(Rc::new(path_alphabet(set, pt * 65536)))),
            );
        }
        // stmaryrd and upgreek fonts, where the profile's data has them (Computer Modern)
        for (f, names) in PACKAGE_FAMILIES {
            if names.iter().all(|n| data.tfm.contains_key(*n)) {
                let get = |i: usize| cache.get(names[i], None).map(Some);
                fams.insert(f, [get(0)?, get(1)?, get(2)?]);
            }
        }
        let env = make_env(fams.clone(), latex_params());
        let bold_env = make_env(bold_fams.clone(), latex_params());
        Ok(Engine {
            data,
            cache,
            fams,
            bold_fams,
            env,
            bold_env,
            role,
            text,
            text_bold,
            path_ops,
            measure: options.measure,
            fallback_family: RefCell::new("serif".into()),
            native_fonts: RefCell::new(HashMap::new()),
            array_col_sep: 1000,
            array_row_sep: 1000,
            align_row_sep: 1000,
            spacing_applied: String::new(),
        })
    }

    /// A copy of the normal math environment (to change some of its parameters).
    pub fn env_copy(&self) -> MathEnv {
        env_like(&self.env, &self.fams)
    }

    /// A copy of the bold math environment.
    pub fn bold_env_copy(&self) -> MathEnv {
        env_like(&self.bold_env, &self.bold_fams)
    }

    /// A font for characters missing from the TeX fonts (Chinese), at a size in sp.
    pub fn fallback(&self, size: i64) -> Font {
        let family = self.fallback_family.borrow().clone();
        let key = format!("{family}@{size}");
        let mut cache = self.native_fonts.borrow_mut();
        cache
            .entry(key)
            .or_insert_with(|| {
                Rc::new(TexFont::native(
                    &family,
                    size,
                    self.measure.clone(),
                    "",
                    None,
                ))
            })
            .clone()
    }

    /// The user's spacing adjustments (None for LaTeX's): they scale the math font parameters and LaTeX's
    /// spacing values of every formula laid out after this.
    pub fn set_spacing(&mut self, spacing: Option<&Spacing>) {
        let mut keys: Vec<String> = spacing
            .map(|s| s.iter().map(|(k, v)| format!("{k}={v}")).collect())
            .unwrap_or_default();
        keys.sort();
        let key = keys.join(",");
        if key == self.spacing_applied {
            return;
        }
        self.spacing_applied = key;
        let (sy, ex) = spacing_param_scales(spacing);
        let pm = |k: &str| spacing_percent(spacing, k) * 10;
        let p: LatexParams = latex_params();
        let muskip = |g: GlueSpec, m: i64| GlueSpec {
            width: scale_permille(g.width, m),
            stretch: scale_permille(g.stretch, m),
            shrink: scale_permille(g.shrink, m),
            ..g
        };
        for env in [&mut self.env, &mut self.bold_env] {
            env.sy_scale = sy.clone();
            env.ex_scale = ex.clone();
            env.radical_gap = if pm("radicalGap") == 1000 {
                None
            } else {
                Some(pm("radicalGap"))
            };
            env.script_space = scale_permille(p.script_space, pm("scriptSpace"));
            env.delimiter_factor =
                crate::arith::js_round((p.delimiter_factor * pm("delimiterSize")) as f64 / 1000.0);
            env.thin_mu_skip = muskip(p.thin_mu_skip, pm("thinSpace"));
            env.med_mu_skip = muskip(p.med_mu_skip, pm("medSpace"));
            env.thick_mu_skip = muskip(p.thick_mu_skip, pm("thickSpace"));
        }
        self.array_col_sep = pm("arrayColSep");
        self.array_row_sep = pm("arrayRowSep");
        self.align_row_sep = pm("alignRowSep");
    }
}
