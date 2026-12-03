//! The engine's data, built into the program: font metrics, LaTeX's recorded meanings and math lists, text fonts,
//! the two font profiles and every glyph outline (ui/kernel/data). Each part is read from its JSON once, when first
//! needed.

use crate::svg::GlyphTable;
use crate::tfm::TfmData;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// LaTeX's meanings of commands and its \mathcode and \delcode tables (latex-meanings.json).
#[derive(Deserialize, Default)]
pub struct Meanings {
    pub commands: HashMap<String, String>,
    #[serde(default)]
    pub robust: HashMap<String, String>,
    pub mathcode: HashMap<String, i64>,
    pub delcode: HashMap<String, i64>,
}

/// A math list LaTeX recorded for a command (latex-templates.json, latex-onearg.json).
#[derive(Deserialize)]
pub struct Template {
    pub mathlist: Vec<Value>,
    pub fontids: HashMap<String, String>,
}

/// The NFSS defaults of a profile: encoding, \rmdefault, \sfdefault, \ttdefault, text/script/scriptscript sizes.
#[derive(Deserialize, Clone)]
pub struct TextSetup {
    pub encoding: String,
    pub rm: String,
    pub sf: String,
    pub tt: String,
    pub sizes: Vec<String>,
}

/// A font profile's math setup as LaTeX has it after its preamble (profile.json).
#[derive(Deserialize)]
pub struct ProfileData {
    pub fams: HashMap<String, Vec<String>>,
    pub roles: HashMap<String, i64>,
    #[serde(default)]
    pub skewchar: HashMap<String, i64>,
    #[serde(default)]
    pub params: HashMap<String, HashMap<String, i64>>,
    pub text: TextSetup,
    pub bold: Option<HashMap<String, i64>>,
    pub boldmath: Option<HashMap<String, Vec<String>>>,
}

/// What the layout engine of one profile reads (LayoutData).
pub struct LayoutData {
    pub tfm: HashMap<String, TfmData>,
    pub meanings: Meanings,
    pub templates: HashMap<String, Template>,
    pub onearg: HashMap<String, Template>,
    pub text_fonts: HashMap<String, String>,
    pub profile: ProfileData,
    /// the families of the fonts' web faces (by TFM name)
    pub fonts: Vec<(String, String)>,
}

#[derive(Deserialize)]
struct FontFace {
    tfm: String,
    family: String,
}

fn json<T: for<'de> Deserialize<'de>>(text: &str, what: &str) -> T {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("built-in data {what}: {e}"))
}

fn faces(text: &str) -> Vec<(String, String)> {
    json::<Vec<FontFace>>(text, "fonts.json")
        .into_iter()
        .map(|f| (f.tfm, f.family))
        .collect()
}

macro_rules! data {
    ($path:literal) => {
        include_str!(concat!("../../../../ui/kernel/data/", $path))
    };
}

/// Computer Modern ("katex").
pub fn cm() -> &'static LayoutData {
    static CM: OnceLock<LayoutData> = OnceLock::new();
    CM.get_or_init(|| LayoutData {
        tfm: json(data!("tfm.json"), "tfm.json"),
        meanings: json(data!("latex-meanings.json"), "latex-meanings.json"),
        templates: json(data!("latex-templates.json"), "latex-templates.json"),
        onearg: json(data!("latex-onearg.json"), "latex-onearg.json"),
        text_fonts: json(data!("text-fonts.json"), "text-fonts.json"),
        profile: json(data!("profile.json"), "profile.json"),
        fonts: faces(data!("fonts.json")),
    })
}

/// newtxtext + newtxmath ("times"); the fonts it shares with Computer Modern (rsfs, ...) come from the main data.
pub fn ntx() -> &'static LayoutData {
    static NTX: OnceLock<LayoutData> = OnceLock::new();
    NTX.get_or_init(|| {
        let mut tfm: HashMap<String, TfmData> = json(data!("tfm.json"), "tfm.json");
        let own: HashMap<String, TfmData> =
            json(data!("profiles/ntx/tfm.json"), "profiles/ntx/tfm.json");
        tfm.extend(own);
        let mut fonts = faces(data!("fonts.json"));
        fonts.extend(faces(data!("profiles/ntx/fonts.json")));
        LayoutData {
            tfm,
            meanings: json(data!("profiles/ntx/latex-meanings.json"), "ntx meanings"),
            templates: json(data!("profiles/ntx/latex-templates.json"), "ntx templates"),
            onearg: json(data!("profiles/ntx/latex-onearg.json"), "ntx onearg"),
            text_fonts: json(data!("profiles/ntx/text-fonts.json"), "ntx text fonts"),
            profile: json(data!("profiles/ntx/profile.json"), "ntx profile"),
            fonts,
        }
    })
}

/// Outlines drawn from STIX Two Math: the rare integrals (\sumint, ...) and bbm's double-struck alphabet.
pub fn rare_integrals() -> &'static Value {
    static V: OnceLock<Value> = OnceLock::new();
    V.get_or_init(|| json(data!("rare-integral-glyphs.json"), "rare integrals"))
}

pub fn double_struck() -> &'static Value {
    static V: OnceLock<Value> = OnceLock::new();
    V.get_or_init(|| json(data!("double-struck-glyphs.json"), "double-struck"))
}

/// exam-zh's signs: the generated TypeScript table, read line by line (unitsPerEm 1000; sizes 10, 7, 5 pt).
pub fn exam_zh_source() -> &'static str {
    include_str!("../../../../ui/kernel/src/layout/exam-zh-signs.generated.ts")
}

/// The outlines of a TeX font for a profile ("cm" or "ntx": the newtx profile's own, then the main ones); None
/// when the app has none.
pub fn glyph_table(ntx: bool, tfm: &str) -> Option<&'static GlyphTable> {
    type Loaded = HashMap<(bool, String), Option<&'static GlyphTable>>;
    static LOADED: OnceLock<Mutex<Loaded>> = OnceLock::new();
    let loaded = LOADED.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = loaded.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = map.get(&(ntx, tfm.to_string())) {
        return *t;
    }
    let find =
        |list: &[(&str, &'static str)]| list.iter().find(|(n, _)| *n == tfm).map(|(_, t)| *t);
    let text = if ntx {
        find(NTX_GLYPHS).or_else(|| find(CM_GLYPHS))
    } else {
        find(CM_GLYPHS)
    };
    let table = text.map(|t| &*Box::leak(Box::new(json::<GlyphTable>(t, tfm))));
    map.insert((ntx, tfm.to_string()), table);
    table
}

pub(super) const CM_GLYPHS: &[(&str, &str)] = &[
    (
        "cmbsy10",
        include_str!("../../../../ui/kernel/data/glyphs/cmbsy10.json"),
    ),
    (
        "cmbsy5",
        include_str!("../../../../ui/kernel/data/glyphs/cmbsy5.json"),
    ),
    (
        "cmbsy7",
        include_str!("../../../../ui/kernel/data/glyphs/cmbsy7.json"),
    ),
    (
        "cmbx10",
        include_str!("../../../../ui/kernel/data/glyphs/cmbx10.json"),
    ),
    (
        "cmbx5",
        include_str!("../../../../ui/kernel/data/glyphs/cmbx5.json"),
    ),
    (
        "cmbx6",
        include_str!("../../../../ui/kernel/data/glyphs/cmbx6.json"),
    ),
    (
        "cmbx7",
        include_str!("../../../../ui/kernel/data/glyphs/cmbx7.json"),
    ),
    (
        "cmbx8",
        include_str!("../../../../ui/kernel/data/glyphs/cmbx8.json"),
    ),
    (
        "cmbx9",
        include_str!("../../../../ui/kernel/data/glyphs/cmbx9.json"),
    ),
    (
        "cmex10",
        include_str!("../../../../ui/kernel/data/glyphs/cmex10.json"),
    ),
    (
        "cmex7",
        include_str!("../../../../ui/kernel/data/glyphs/cmex7.json"),
    ),
    (
        "cmex8",
        include_str!("../../../../ui/kernel/data/glyphs/cmex8.json"),
    ),
    (
        "cmex9",
        include_str!("../../../../ui/kernel/data/glyphs/cmex9.json"),
    ),
    (
        "cmmi10",
        include_str!("../../../../ui/kernel/data/glyphs/cmmi10.json"),
    ),
    (
        "cmmi5",
        include_str!("../../../../ui/kernel/data/glyphs/cmmi5.json"),
    ),
    (
        "cmmi6",
        include_str!("../../../../ui/kernel/data/glyphs/cmmi6.json"),
    ),
    (
        "cmmi7",
        include_str!("../../../../ui/kernel/data/glyphs/cmmi7.json"),
    ),
    (
        "cmmi8",
        include_str!("../../../../ui/kernel/data/glyphs/cmmi8.json"),
    ),
    (
        "cmmi9",
        include_str!("../../../../ui/kernel/data/glyphs/cmmi9.json"),
    ),
    (
        "cmmib10",
        include_str!("../../../../ui/kernel/data/glyphs/cmmib10.json"),
    ),
    (
        "cmmib5",
        include_str!("../../../../ui/kernel/data/glyphs/cmmib5.json"),
    ),
    (
        "cmmib7",
        include_str!("../../../../ui/kernel/data/glyphs/cmmib7.json"),
    ),
    (
        "cmr10",
        include_str!("../../../../ui/kernel/data/glyphs/cmr10.json"),
    ),
    (
        "cmr5",
        include_str!("../../../../ui/kernel/data/glyphs/cmr5.json"),
    ),
    (
        "cmr6",
        include_str!("../../../../ui/kernel/data/glyphs/cmr6.json"),
    ),
    (
        "cmr7",
        include_str!("../../../../ui/kernel/data/glyphs/cmr7.json"),
    ),
    (
        "cmr8",
        include_str!("../../../../ui/kernel/data/glyphs/cmr8.json"),
    ),
    (
        "cmr9",
        include_str!("../../../../ui/kernel/data/glyphs/cmr9.json"),
    ),
    (
        "cmss10",
        include_str!("../../../../ui/kernel/data/glyphs/cmss10.json"),
    ),
    (
        "cmss8",
        include_str!("../../../../ui/kernel/data/glyphs/cmss8.json"),
    ),
    (
        "cmss9",
        include_str!("../../../../ui/kernel/data/glyphs/cmss9.json"),
    ),
    (
        "cmsy10",
        include_str!("../../../../ui/kernel/data/glyphs/cmsy10.json"),
    ),
    (
        "cmsy5",
        include_str!("../../../../ui/kernel/data/glyphs/cmsy5.json"),
    ),
    (
        "cmsy6",
        include_str!("../../../../ui/kernel/data/glyphs/cmsy6.json"),
    ),
    (
        "cmsy7",
        include_str!("../../../../ui/kernel/data/glyphs/cmsy7.json"),
    ),
    (
        "cmsy8",
        include_str!("../../../../ui/kernel/data/glyphs/cmsy8.json"),
    ),
    (
        "cmsy9",
        include_str!("../../../../ui/kernel/data/glyphs/cmsy9.json"),
    ),
    (
        "cmti10",
        include_str!("../../../../ui/kernel/data/glyphs/cmti10.json"),
    ),
    (
        "cmti7",
        include_str!("../../../../ui/kernel/data/glyphs/cmti7.json"),
    ),
    (
        "cmti8",
        include_str!("../../../../ui/kernel/data/glyphs/cmti8.json"),
    ),
    (
        "cmti9",
        include_str!("../../../../ui/kernel/data/glyphs/cmti9.json"),
    ),
    (
        "cmtt10",
        include_str!("../../../../ui/kernel/data/glyphs/cmtt10.json"),
    ),
    (
        "cmtt8",
        include_str!("../../../../ui/kernel/data/glyphs/cmtt8.json"),
    ),
    (
        "cmtt9",
        include_str!("../../../../ui/kernel/data/glyphs/cmtt9.json"),
    ),
    (
        "esint10",
        include_str!("../../../../ui/kernel/data/glyphs/esint10.json"),
    ),
    (
        "eufm10",
        include_str!("../../../../ui/kernel/data/glyphs/eufm10.json"),
    ),
    (
        "eufm5",
        include_str!("../../../../ui/kernel/data/glyphs/eufm5.json"),
    ),
    (
        "eufm7",
        include_str!("../../../../ui/kernel/data/glyphs/eufm7.json"),
    ),
    (
        "eurm10",
        include_str!("../../../../ui/kernel/data/glyphs/eurm10.json"),
    ),
    (
        "eurm5",
        include_str!("../../../../ui/kernel/data/glyphs/eurm5.json"),
    ),
    (
        "eurm7",
        include_str!("../../../../ui/kernel/data/glyphs/eurm7.json"),
    ),
    (
        "line10",
        include_str!("../../../../ui/kernel/data/glyphs/line10.json"),
    ),
    (
        "msam10",
        include_str!("../../../../ui/kernel/data/glyphs/msam10.json"),
    ),
    (
        "msam5",
        include_str!("../../../../ui/kernel/data/glyphs/msam5.json"),
    ),
    (
        "msam7",
        include_str!("../../../../ui/kernel/data/glyphs/msam7.json"),
    ),
    (
        "msbm10",
        include_str!("../../../../ui/kernel/data/glyphs/msbm10.json"),
    ),
    (
        "msbm5",
        include_str!("../../../../ui/kernel/data/glyphs/msbm5.json"),
    ),
    (
        "msbm7",
        include_str!("../../../../ui/kernel/data/glyphs/msbm7.json"),
    ),
    (
        "rsfs10",
        include_str!("../../../../ui/kernel/data/glyphs/rsfs10.json"),
    ),
    (
        "rsfs5",
        include_str!("../../../../ui/kernel/data/glyphs/rsfs5.json"),
    ),
    (
        "rsfs7",
        include_str!("../../../../ui/kernel/data/glyphs/rsfs7.json"),
    ),
    (
        "stmary10",
        include_str!("../../../../ui/kernel/data/glyphs/stmary10.json"),
    ),
    (
        "stmary5",
        include_str!("../../../../ui/kernel/data/glyphs/stmary5.json"),
    ),
    (
        "stmary7",
        include_str!("../../../../ui/kernel/data/glyphs/stmary7.json"),
    ),
];
pub(super) const NTX_GLYPHS: &[(&str, &str)] = &[
    (
        "ntx-Bold-tlf-ot1",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntx-Bold-tlf-ot1.json"),
    ),
    (
        "ntx-BoldItalic-tlf-ot1",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntx-BoldItalic-tlf-ot1.json"),
    ),
    (
        "ntx-BoldItalic-tlf-sc-ot1",
        include_str!(
            "../../../../ui/kernel/data/profiles/ntx/glyphs/ntx-BoldItalic-tlf-sc-ot1.json"
        ),
    ),
    (
        "ntx-Italic-tlf-ot1",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntx-Italic-tlf-ot1.json"),
    ),
    (
        "ntx-Italic-tlf-sc-ot1",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntx-Italic-tlf-sc-ot1.json"),
    ),
    (
        "ntx-Regular-tlf-ot1",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntx-Regular-tlf-ot1.json"),
    ),
    (
        "ntxbexa",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbexa.json"),
    ),
    (
        "ntxbexx",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbexx.json"),
    ),
    (
        "ntxbmi",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbmi.json"),
    ),
    (
        "ntxbmi5",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbmi5.json"),
    ),
    (
        "ntxbmi7",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbmi7.json"),
    ),
    (
        "ntxbmia",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbmia.json"),
    ),
    (
        "ntxbsy",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbsy.json"),
    ),
    (
        "ntxbsy5",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbsy5.json"),
    ),
    (
        "ntxbsy7",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbsy7.json"),
    ),
    (
        "ntxbsyc",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbsyc.json"),
    ),
    (
        "ntxbsym",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxbsym.json"),
    ),
    (
        "ntxexa",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxexa.json"),
    ),
    (
        "ntxexx",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxexx.json"),
    ),
    (
        "ntxmi",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxmi.json"),
    ),
    (
        "ntxmi5",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxmi5.json"),
    ),
    (
        "ntxmi7",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxmi7.json"),
    ),
    (
        "ntxmia",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxmia.json"),
    ),
    (
        "ntxsy",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxsy.json"),
    ),
    (
        "ntxsy5",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxsy5.json"),
    ),
    (
        "ntxsy7",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxsy7.json"),
    ),
    (
        "ntxsyc",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxsyc.json"),
    ),
    (
        "ntxsym",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxsym.json"),
    ),
    (
        "ntxth-Italic-tlf-ot1",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/ntxth-Italic-tlf-ot1.json"),
    ),
    (
        "rm-qhvb",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/rm-qhvb.json"),
    ),
    (
        "rm-qhvbi-sc",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/rm-qhvbi-sc.json"),
    ),
    (
        "rm-qhvbi",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/rm-qhvbi.json"),
    ),
    (
        "rm-qhvr",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/rm-qhvr.json"),
    ),
    (
        "rm-qhvri-sc",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/rm-qhvri-sc.json"),
    ),
    (
        "rm-qhvri",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/rm-qhvri.json"),
    ),
    (
        "txbtt",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/txbtt.json"),
    ),
    (
        "txbttsc",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/txbttsc.json"),
    ),
    (
        "txbttsl",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/txbttsl.json"),
    ),
    (
        "txtt",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/txtt.json"),
    ),
    (
        "txttsc",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/txttsc.json"),
    ),
    (
        "txttsl",
        include_str!("../../../../ui/kernel/data/profiles/ntx/glyphs/txttsl.json"),
    ),
];
