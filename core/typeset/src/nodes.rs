//! Box, glue, kern, rule and character nodes (tex.web part 10). Lists are vectors. Every node may carry `tag`, the id
//! of the formula atom that produced it; tags never affect a dimension.

use crate::arith::NULL_FLAG;
use crate::tfm::Font;

pub const HLIST_NODE: u8 = 0;
pub const VLIST_NODE: u8 = 1;
pub const RULE_NODE: u8 = 2;
pub const MATH_NODE: u8 = 9;
pub const GLUE_NODE: u8 = 10;
pub const KERN_NODE: u8 = 11;
pub const PENALTY_NODE: u8 = 12;
/// not a TeX type code: char nodes are "is_char_node"
pub const CHAR_NODE: u8 = 100;

// glue orders and signs
pub const NORMAL: u8 = 0;
pub const FIL: usize = 1;
pub const FILL: usize = 2;
pub const FILLL: usize = 3;
pub const STRETCHING: u8 = 1;
pub const SHRINKING: u8 = 2;

// glue subtypes
pub const COND_MATH_GLUE: u8 = 98;
pub const MU_GLUE: u8 = 99;
pub const A_LEADERS: u8 = 100;
pub const C_LEADERS: u8 = 101;
pub const X_LEADERS: u8 = 102;

// kern subtypes
pub const EXPLICIT: u8 = 1;
pub const ACC_KERN: u8 = 2;

/// The formula atom a node came from (None: no atom).
pub type Tag = Option<u32>;

#[derive(Debug, Clone)]
pub struct BoxNode {
    pub vertical: bool,
    pub width: i64,
    pub height: i64,
    pub depth: i64,
    pub shift: i64,
    pub list: Vec<Node>,
    pub glue_set: f64,
    pub glue_sign: u8,
    pub glue_order: usize,
    pub tag: Tag,
    /// Editor metadata: role of this box (e.g. "numerator"); never affects layout.
    pub role: Option<&'static str>,
    /// Editor metadata: the branch-start atom of the field this box was made from.
    pub first_tag: Tag,
}

impl BoxNode {
    pub fn type_code(&self) -> u8 {
        if self.vertical {
            VLIST_NODE
        } else {
            HLIST_NODE
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuleNode {
    pub width: i64,
    pub height: i64,
    pub depth: i64,
    pub tag: Tag,
    /// colour of the rule (\colorbox backgrounds, \fcolorbox frames); default: the atom's
    pub color: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlueSpec {
    pub width: i64,
    pub stretch: i64,
    pub stretch_order: usize,
    pub shrink: i64,
    pub shrink_order: usize,
}

#[derive(Debug, Clone)]
pub enum Leader {
    Box(BoxNode),
    Rule(RuleNode),
}

#[derive(Debug, Clone)]
pub struct GlueNode {
    pub spec: GlueSpec,
    pub subtype: u8,
    /// leader box or rule when subtype >= A_LEADERS
    pub leader: Option<Box<Leader>>,
    pub tag: Tag,
}

#[derive(Debug, Clone)]
pub struct KernNode {
    pub width: i64,
    pub subtype: u8,
    pub tag: Tag,
    /// Editor metadata: the italic correction after a character (tex.web 755); never affects layout.
    pub italic: bool,
}

#[derive(Debug, Clone)]
pub enum Node {
    Char { font: Font, ch: i64, tag: Tag },
    Box(BoxNode),
    Rule(RuleNode),
    Glue(GlueNode),
    Kern(KernNode),
    Penalty { penalty: i64, tag: Tag },
    Math { width: i64, subtype: u8, tag: Tag },
}

impl Node {
    pub fn type_code(&self) -> u8 {
        match self {
            Node::Char { .. } => CHAR_NODE,
            Node::Box(b) => b.type_code(),
            Node::Rule(_) => RULE_NODE,
            Node::Glue(_) => GLUE_NODE,
            Node::Kern(_) => KERN_NODE,
            Node::Penalty { .. } => PENALTY_NODE,
            Node::Math { .. } => MATH_NODE,
        }
    }

    pub fn tag(&self) -> Tag {
        match self {
            Node::Char { tag, .. } | Node::Penalty { tag, .. } | Node::Math { tag, .. } => *tag,
            Node::Box(b) => b.tag,
            Node::Rule(r) => r.tag,
            Node::Glue(g) => g.tag,
            Node::Kern(k) => k.tag,
        }
    }

    pub fn is_char(&self) -> bool {
        matches!(self, Node::Char { .. })
    }
}

pub const ZERO_GLUE: GlueSpec = GlueSpec {
    width: 0,
    stretch: 0,
    stretch_order: 0,
    shrink: 0,
    shrink_order: 0,
};
pub const SS_GLUE: GlueSpec = GlueSpec {
    width: 0,
    stretch: 65536,
    stretch_order: FIL,
    shrink: 65536,
    shrink_order: FIL,
};

pub fn new_null_box(tag: Tag) -> BoxNode {
    BoxNode {
        vertical: false,
        width: 0,
        height: 0,
        depth: 0,
        shift: 0,
        list: Vec::new(),
        glue_set: 0.0,
        glue_sign: NORMAL,
        glue_order: 0,
        tag,
        role: None,
        first_tag: None,
    }
}

pub fn new_rule(tag: Tag) -> RuleNode {
    RuleNode {
        width: NULL_FLAG,
        height: NULL_FLAG,
        depth: NULL_FLAG,
        tag,
        color: None,
    }
}

pub fn new_kern(width: i64, tag: Tag) -> Node {
    Node::Kern(KernNode {
        width,
        subtype: NORMAL,
        tag,
        italic: false,
    })
}

pub fn new_glue(spec: GlueSpec, tag: Tag) -> GlueNode {
    GlueNode {
        spec,
        subtype: NORMAL,
        leader: None,
        tag,
    }
}

pub fn new_penalty(penalty: i64, tag: Tag) -> Node {
    Node::Penalty { penalty, tag }
}

pub fn new_character(font: Font, ch: i64, tag: Tag) -> Node {
    Node::Char { font, ch, tag }
}
