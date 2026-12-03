//! Math lists in the JSON form of the LaTeX comparison cases (TeX's \showlists, parsed) as engine noads. Used for
//! LaTeX templates and tests.

use crate::arith::{decimal_to_scaled as sp, MAX_DIMEN, NULL_FLAG};
use crate::latex::FontCache;
use crate::noads::*;
use crate::nodes::{
    BoxNode, GlueNode, GlueSpec, KernNode, Leader, Node, RuleNode, Tag, COND_MATH_GLUE, FIL, FILL,
    FILLL, MU_GLUE, NORMAL, ZERO_GLUE,
};
use crate::pack::{hpack, vpackage, EXACTLY};
use serde_json::Value;
use std::collections::HashMap;

pub fn noad_type(name: &str) -> Option<u8> {
    Some(match name {
        "mathord" => ORD_NOAD,
        "mathop" => OP_NOAD,
        "mathbin" => BIN_NOAD,
        "mathrel" => REL_NOAD,
        "mathopen" => OPEN_NOAD,
        "mathclose" => CLOSE_NOAD,
        "mathpunct" => PUNCT_NOAD,
        "mathinner" => INNER_NOAD,
        "overline" => OVER_NOAD,
        "underline" => UNDER_NOAD,
        "vcenter" => VCENTER_NOAD,
        _ => return None,
    })
}

fn style_code(name: &str) -> i64 {
    match name {
        "display" => 0,
        "text" => 2,
        "script" => 4,
        _ => 6,
    }
}

fn order(unit: Option<&str>) -> usize {
    match unit {
        Some("fil") => FIL,
        Some("fill") => FILL,
        Some("filll") => FILLL,
        _ => 0,
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

type R<T> = Result<T, String>;

pub struct MlistJson<'c> {
    font_ids: HashMap<String, String>,
    cache: &'c FontCache,
    /// tag given to every node and noad created by the conversion
    pub tag: Tag,
    /// the field of a character (the adapter puts letters in the editor's letter font)
    pub char_field: Box<dyn Fn(i64, i64) -> Field + 'c>,
}

impl<'c> MlistJson<'c> {
    pub fn new(cache: &'c FontCache) -> Self {
        MlistJson {
            font_ids: HashMap::new(),
            cache,
            tag: None,
            char_field: Box::new(char_field),
        }
    }

    pub fn convert(
        &mut self,
        list: &[Value],
        font_ids: &HashMap<String, String>,
        tag: Tag,
    ) -> R<Vec<MItem>> {
        self.font_ids = font_ids.clone();
        self.tag = tag;
        list.iter().map(|it| self.item(it)).collect()
    }

    fn delim(d: &Value) -> Delimiter {
        Delimiter {
            small_fam: int(&d["smallFam"]),
            small_char: int(&d["smallCode"]),
            large_fam: int(&d["largeFam"]),
            large_char: int(&d["largeCode"]),
        }
    }

    pub fn field(&self, f: &Value) -> R<Field> {
        if f.is_null() {
            return Ok(empty_field());
        }
        match s(&f["kind"]) {
            "char" => Ok((self.char_field)(int(&f["fam"]), int(&f["code"]))),
            "list" => Ok(mlist_field(
                f["list"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
                    .iter()
                    .map(|it| self.item(it))
                    .collect::<R<_>>()?,
            )),
            "box" => Ok(box_field(self.boxed(&f["box"])?)),
            other => Err(format!("unsupported field kind {other}")),
        }
    }

    fn list(&self, v: &Value) -> R<Vec<MItem>> {
        v.as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .map(|it| self.item(it))
            .collect()
    }

    pub fn item(&self, it: &Value) -> R<MItem> {
        let tag = self.tag;
        let kind = s(&it["type"]);
        if let Some(t) = noad_type(kind) {
            let mut n = new_noad(t, tag);
            match it["limits"].as_str() {
                Some("limits") => n.subtype = LIMITS,
                Some("nolimits") => n.subtype = NO_LIMITS,
                _ => {}
            }
            n.nucleus = self.field(&it["nucleus"])?;
            n.sup = self.field(&it["sup"])?;
            n.sub = self.field(&it["sub"])?;
            return Ok(MItem::Noad(Box::new(n)));
        }
        Ok(match kind {
            "radical" => {
                let mut n = new_noad(RADICAL_NOAD, tag);
                n.left_delim = Some(Self::delim(&it["delim"]));
                n.nucleus = self.field(&it["nucleus"])?;
                n.sup = self.field(&it["sup"])?;
                n.sub = self.field(&it["sub"])?;
                MItem::Noad(Box::new(n))
            }
            "accent" => {
                let mut n = new_noad(ACCENT_NOAD, tag);
                n.accent_chr = Some(char_field(int(&it["fam"]), int(&it["code"])));
                n.nucleus = self.field(&it["nucleus"])?;
                n.sup = self.field(&it["sup"])?;
                n.sub = self.field(&it["sub"])?;
                MItem::Noad(Box::new(n))
            }
            "left" | "right" | "middle" => {
                let mut n = new_noad(
                    if kind == "left" {
                        LEFT_NOAD
                    } else {
                        RIGHT_NOAD
                    },
                    tag,
                );
                if kind == "middle" {
                    n.subtype = MIDDLE_NOAD;
                }
                n.delim = Some(Self::delim(&it["delim"]));
                MItem::Noad(Box::new(n))
            }
            "fraction" => {
                let mut n = new_noad(FRACTION_NOAD, tag);
                let t = s(&it["thickness"]);
                n.thickness = Some(if t == "default" { DEFAULT_CODE } else { sp(t) });
                n.num = Some(self.field(&it["num"])?);
                n.den = Some(self.field(&it["den"])?);
                if !it["left"].is_null() {
                    n.left_delim = Some(Self::delim(&it["left"]));
                }
                if !it["right"].is_null() {
                    n.right_delim = Some(Self::delim(&it["right"]));
                }
                MItem::Noad(Box::new(n))
            }
            "style" => MItem::Style {
                style: style_code(s(&it["style"])),
                tag,
            },
            "choice" => MItem::Choice(Box::new(ChoiceItem {
                display: self.list(&it["display"])?,
                text: self.list(&it["text"])?,
                script: self.list(&it["script"])?,
                script_script: self.list(&it["scriptscript"])?,
                tag,
            })),
            "glue" => {
                if s(&it["kind"]) == "nonscript" {
                    MItem::Node(Node::Glue(GlueNode {
                        spec: ZERO_GLUE,
                        subtype: COND_MATH_GLUE,
                        leader: None,
                        tag,
                    }))
                } else {
                    let spec = Self::spec(&it["spec"]);
                    let subtype = if s(&it["kind"]) == "mu" {
                        MU_GLUE
                    } else {
                        NORMAL
                    };
                    MItem::Node(Node::Glue(GlueNode {
                        spec,
                        subtype,
                        leader: None,
                        tag,
                    }))
                }
            }
            "kern" => MItem::Node(Node::Kern(KernNode {
                width: sp(s(&it["width"])),
                subtype: if it["mu"].as_bool().unwrap_or(false) {
                    MU_GLUE
                } else {
                    NORMAL
                },
                tag,
                italic: false,
            })),
            "penalty" => MItem::Node(Node::Penalty {
                penalty: int(&it["value"]),
                tag,
            }),
            // a \vrule in math mode (amsopn's \varliminf: \vrule\@depth.2\ex@\@width\z@)
            "rule" => MItem::Node(Node::Rule(self.rule(it))),
            other => return Err(format!("unsupported mlist item {other}")),
        })
    }

    fn spec(s_: &Value) -> GlueSpec {
        GlueSpec {
            width: sp(s(&s_["width"])),
            stretch: sp(s(&s_["stretch"])),
            stretch_order: order(s_["stretchUnit"].as_str()),
            shrink: sp(s(&s_["shrink"])),
            shrink_order: order(s_["shrinkUnit"].as_str()),
        }
    }

    fn dim(text: &str) -> i64 {
        if text == "*" {
            NULL_FLAG
        } else {
            sp(text)
        }
    }

    fn rule(&self, it: &Value) -> RuleNode {
        RuleNode {
            height: Self::dim(s(&it["height"])),
            depth: Self::dim(s(&it["depth"])),
            width: Self::dim(s(&it["width"])),
            tag: self.tag,
            color: None,
        }
    }

    pub fn hitem(&self, it: &Value) -> R<Node> {
        let tag = self.tag;
        Ok(match s(&it["type"]) {
            "char" => {
                let id = match &it["fontid"] {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                let name = self
                    .font_ids
                    .get(&id)
                    .ok_or_else(|| format!("unknown font id {id}"))?;
                let font = self.cache.by_fontname(name)?.ok_or("nullfont character")?;
                Node::Char {
                    font,
                    ch: int(&it["code"]),
                    tag,
                }
            }
            "math" => Node::Math {
                width: sp(s(&it["width"])),
                subtype: 0,
                tag,
            },
            "kern" => Node::Kern(KernNode {
                width: sp(s(&it["width"])),
                subtype: if it["explicit"].as_bool().unwrap_or(false) {
                    1
                } else {
                    NORMAL
                },
                tag,
                italic: false,
            }),
            "rule" => Node::Rule(self.rule(it)),
            "glue" => {
                let subtype = match it["leaders"].as_str() {
                    Some("c") => 101,
                    Some("x") => 102,
                    Some(_) => 100,
                    None => NORMAL,
                };
                let leader = if it["leader"].is_null() {
                    None
                } else {
                    Some(Box::new(match self.hitem(&it["leader"])? {
                        Node::Box(b) => Leader::Box(b),
                        Node::Rule(r) => Leader::Rule(r),
                        _ => return Err("a leader is a box or a rule".into()),
                    }))
                };
                Node::Glue(GlueNode {
                    spec: Self::spec(&it["spec"]),
                    subtype,
                    leader,
                    tag,
                })
            }
            "penalty" => Node::Penalty {
                penalty: int(&it["value"]),
                tag,
            },
            "hbox" | "vbox" => Node::Box(self.boxed(it)?),
            other => return Err(format!("unsupported box item {other}")),
        })
    }

    /// Rebuild a finished box; glue is re-set from the exact size, as TeX packed it.
    pub fn boxed(&self, b: &Value) -> R<BoxNode> {
        let items = b["content"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .map(|x| self.hitem(x))
            .collect::<R<Vec<_>>>()?;
        let raw: Vec<i64> = b["raw"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .map(|v| sp(s(v)))
            .collect();
        let [h, d, w] = raw[..] else {
            return Err("a box needs its raw height, depth and width".into());
        };
        let mut r = if s(&b["type"]) == "hbox" {
            hpack(items, w, EXACTLY, self.tag)
        } else {
            vpackage(items, h, EXACTLY, MAX_DIMEN, self.tag)?
        };
        r.width = w;
        r.height = h;
        r.depth = d;
        r.shift = b["shift"].as_str().map_or(0, sp);
        Ok(r)
    }
}
