//! What the comparison tests share: the repository's data, the font cache, one LaTeX comparison case typeset from
//! its own math list (as ui/kernel/test/oracle-compare.ts does), and the comparison of a result with LaTeX's.

#![allow(dead_code)]

use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use typeset::arith::{js_round, print_scaled};
use typeset::latex::{latex_params, make_env, FamilyTable, FontCache, FontSetup};
use typeset::mlist_json::MlistJson;
use typeset::noads::TEXT_STYLE;
use typeset::nodes::{BoxNode, Node};
use typeset::pack::hpack_natural;
use typeset::shipout::{PlacedGlyph, PlacedRule};
use typeset::tfm::TfmData;
use typeset::Typesetter;

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

pub fn cache() -> FontCache {
    let text =
        std::fs::read_to_string(repo().join("core/typeset/data/tfm.json")).expect("tfm.json");
    let tfm: HashMap<String, TfmData> = serde_json::from_str(&text).expect("tfm data");
    FontCache::new(Rc::new(tfm), FontSetup::default())
}

fn families(cache: &FontCache, fonts: &Value) -> Result<FamilyTable, String> {
    let mut t = FamilyTable::new();
    for (fam, f) in fonts.as_object().ok_or("fonts")? {
        let get = |k: &str| cache.by_fontname(f[k].as_str().unwrap_or("nullfont"));
        t.insert(
            fam.parse().map_err(|_| "family")?,
            [get("text")?, get("script")?, get("scriptscript")?],
        );
    }
    Ok(t)
}

/// The corpus cases, as "dir/name", in the order the TypeScript tests read them.
pub fn case_files() -> Vec<(String, PathBuf)> {
    case_files_in(&repo().join("testing/corpus/tex-layout/cases"))
}

/// The cases under `root` (one directory per group), as "dir/name", sorted.
pub fn case_files_in(root: &Path) -> Vec<(String, PathBuf)> {
    let mut dirs: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    dirs.sort();
    let mut out = Vec::new();
    for dir in dirs {
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        files.sort();
        for file in files {
            let name = format!(
                "{}/{}",
                dir.file_name().unwrap().to_string_lossy(),
                file.file_name().unwrap().to_string_lossy()
            );
            out.push((name, file));
        }
    }
    out
}

/// A case's math list typeset in text style between two math nodes, packed: the case's JSON and the box.
pub fn layout_case(cache: &FontCache, file: &Path) -> Result<(Value, BoxNode), String> {
    let c: Value = serde_json::from_str(&std::fs::read_to_string(file).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let font_ids: HashMap<String, String> = c["fontids"]
        .as_object()
        .map(|o| {
            o.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                .collect()
        })
        .unwrap_or_default();
    let env = make_env(families(cache, &c["fonts"])?, latex_params());
    let mut ts = Typesetter::new(&env);
    let mut conv = MlistJson::new(cache);
    let mut mlist = conv.convert(
        c["mathlist"].as_array().map(Vec::as_slice).unwrap_or(&[]),
        &font_ids,
        None,
    )?;
    let hlist = ts.mlist_to_hlist(&mut mlist, TEXT_STYLE, false)?;
    let math = || Node::Math {
        width: 0,
        subtype: 0,
        tag: None,
    };
    let mut list = vec![math()];
    list.extend(hlist);
    list.push(math());
    Ok((c, hpack_natural(list, None)))
}

fn sp(pt: &Value) -> i64 {
    js_round(pt.as_f64().unwrap_or(0.0) * 65536.0)
}

/// The problems of a typeset box against the case's LaTeX output (empty: matches LaTeX to the scaled point):
/// the box, then each glyph (font, size, character, position) and each rule.
pub fn compare_with_latex(
    c: &Value,
    size: (i64, i64, i64),
    glyphs: &[PlacedGlyph],
    rules: &[PlacedRule],
) -> Vec<String> {
    let mut problems = Vec::new();
    let got = format!(
        "{}+{}x{}",
        print_scaled(size.0),
        print_scaled(size.1),
        print_scaled(size.2)
    );
    let raw = &c["box"]["raw"];
    let want = format!(
        "{}+{}x{}",
        raw[0].as_str().unwrap_or(""),
        raw[1].as_str().unwrap_or(""),
        raw[2].as_str().unwrap_or("")
    );
    if want != got {
        problems.push(format!("box {got} != TeX {want}"));
    }
    let want_glyphs = c["glyphs"].as_array().cloned().unwrap_or_default();
    if glyphs.len() != want_glyphs.len() {
        problems.push(format!(
            "glyph count {} != {}",
            glyphs.len(),
            want_glyphs.len()
        ));
    }
    for (i, (g, e)) in glyphs.iter().zip(&want_glyphs).enumerate() {
        let ok = g.font.name == e["font"].as_str().unwrap_or("")
            && g.font.size == sp(&e["size"])
            && g.ch == e["code"].as_i64().unwrap_or(-1)
            && g.x == sp(&e["x"])
            && g.y == sp(&e["y"]);
        if !ok {
            problems.push(format!(
                "glyph {i}: {:?} {} ({},{}) != TeX {} {} ({},{})",
                g.font,
                g.ch,
                g.x,
                g.y,
                e["font"],
                e["code"],
                sp(&e["x"]),
                sp(&e["y"])
            ));
        }
    }
    let want_rules = c["rules"].as_array().cloned().unwrap_or_default();
    if rules.len() != want_rules.len() {
        problems.push(format!(
            "rule count {} != {}",
            rules.len(),
            want_rules.len()
        ));
    }
    for (i, (r, e)) in rules.iter().zip(&want_rules).enumerate() {
        if r.x != sp(&e["x"])
            || r.y != sp(&e["y"])
            || r.width != sp(&e["w"])
            || r.height != sp(&e["h"])
        {
            problems.push(format!(
                "rule {i}: ({},{},{},{}) != TeX ({},{},{},{})",
                r.x,
                r.y,
                r.width,
                r.height,
                sp(&e["x"]),
                sp(&e["y"]),
                sp(&e["w"]),
                sp(&e["h"])
            ));
        }
    }
    problems
}
