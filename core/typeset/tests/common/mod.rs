//! What the comparison tests share: the repository's data, the font cache, and one LaTeX comparison case typeset from
//! its own math list (as ui/kernel/test/oracle-compare.ts does).

#![allow(dead_code)]

use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use typeset::latex::{latex_params, make_env, FamilyTable, FontCache, FontSetup};
use typeset::mlist_json::MlistJson;
use typeset::noads::TEXT_STYLE;
use typeset::nodes::{BoxNode, Node};
use typeset::pack::hpack_natural;
use typeset::tfm::TfmData;
use typeset::Typesetter;

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

pub fn cache() -> FontCache {
    let text = std::fs::read_to_string(repo().join("ui/kernel/data/tfm.json")).expect("tfm.json");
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
    let root = repo().join("testing/corpus/tex-layout/cases");
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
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
