//! Noads, the items of a math list (tex.web 680-698), and the subsidiary styles (tex.web 702): the data the math
//! typesetter (mlist.rs) and the LaTeX adapter build and read.

use crate::arith::div;
use crate::nodes::{BoxNode, Node, Tag, NORMAL};

// noad types (tex.web 682-688) and related codes
pub const STYLE_NODE: u8 = 14;
pub const CHOICE_NODE: u8 = 15;
pub const ORD_NOAD: u8 = 16;
pub const OP_NOAD: u8 = 17;
pub const BIN_NOAD: u8 = 18;
pub const REL_NOAD: u8 = 19;
pub const OPEN_NOAD: u8 = 20;
pub const CLOSE_NOAD: u8 = 21;
pub const PUNCT_NOAD: u8 = 22;
pub const INNER_NOAD: u8 = 23;
pub const RADICAL_NOAD: u8 = 24;
pub const FRACTION_NOAD: u8 = 25;
pub const UNDER_NOAD: u8 = 26;
pub const OVER_NOAD: u8 = 27;
pub const ACCENT_NOAD: u8 = 28;
pub const VCENTER_NOAD: u8 = 29;
pub const LEFT_NOAD: u8 = 30;
pub const RIGHT_NOAD: u8 = 31;

pub const LIMITS: u8 = 1;
pub const NO_LIMITS: u8 = 2;
/// subtype of a right noad representing \middle
pub const MIDDLE_NOAD: u8 = 1;

pub const EMPTY: u8 = 0;
pub const MATH_CHAR: u8 = 1;
pub const SUB_BOX: u8 = 2;
pub const SUB_MLIST: u8 = 3;
pub const MATH_TEXT_CHAR: u8 = 4;

/// thickness of a normal fraction bar
pub const DEFAULT_CODE: i64 = 0o10000000000;

pub const DISPLAY_STYLE: i64 = 0;
pub const TEXT_STYLE: i64 = 2;
pub const SCRIPT_STYLE: i64 = 4;
pub const SCRIPT_SCRIPT_STYLE: i64 = 6;
pub const CRAMPED: i64 = 1;

pub const TEXT_SIZE: i64 = 0;
pub const SCRIPT_SIZE: i64 = 16;
pub const SCRIPT_SCRIPT_SIZE: i64 = 32;

pub const INF_PENALTY: i64 = 10000;

// glue parameter codes used for math spacing (tex.web 224)
pub const THIN_MU_SKIP_CODE: u8 = 15;
pub const MED_MU_SKIP_CODE: u8 = 16;
pub const THICK_MU_SKIP_CODE: u8 = 17;

#[derive(Debug, Clone, Default)]
pub struct Field {
    /// EMPTY | MATH_CHAR | SUB_BOX | SUB_MLIST | MATH_TEXT_CHAR
    pub math_type: u8,
    pub fam: i64,
    pub ch: i64,
    pub boxed: Option<Box<BoxNode>>,
    pub list: Option<Vec<MItem>>,
    /// editor metadata (no effect on layout): branch-start atom of this field
    pub first: Tag,
    /// editor metadata: the atom of a math character that replaced a one-noad list (tex.web 1186)
    pub tag: Tag,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Delimiter {
    pub small_fam: i64,
    pub small_char: i64,
    pub large_fam: i64,
    pub large_char: i64,
}

pub const NULL_DELIMITER: Delimiter = Delimiter {
    small_fam: 0,
    small_char: 0,
    large_fam: 0,
    large_char: 0,
};

#[derive(Debug, Clone, Default)]
pub struct Noad {
    /// ORD_NOAD .. RIGHT_NOAD
    pub kind: u8,
    pub subtype: u8,
    pub nucleus: Field,
    pub sup: Field,
    pub sub: Field,
    /// fraction
    pub thickness: Option<i64>,
    pub num: Option<Field>,
    pub den: Option<Field>,
    /// radical (left_delim), fraction (left/right_delim)
    pub left_delim: Option<Delimiter>,
    pub right_delim: Option<Delimiter>,
    /// left/right noads
    pub delim: Option<Delimiter>,
    /// accent noads
    pub accent_chr: Option<Field>,
    pub new_hlist: Option<Vec<Node>>,
    pub tag: Tag,
    /// tag for the script boxes (the editor atom that owns the scripts)
    pub script_tag: Tag,
    /// An operator whose nucleus is a box that stands for one character (a custom symbol drawn on a large operator):
    /// that character's italic correction, in em of the current size. make_op then sets scripts and limits as for
    /// the character (tex.web 749-750); the box's width already includes it, as a character's clean box does.
    pub italic_em: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct ChoiceItem {
    pub display: Vec<MItem>,
    pub text: Vec<MItem>,
    pub script: Vec<MItem>,
    pub script_script: Vec<MItem>,
    pub tag: Tag,
}

/// An item of a math list: a noad, a style or choice node, or an ordinary node (glue in mu has subtype MU_GLUE).
#[derive(Debug, Clone)]
pub enum MItem {
    Noad(Box<Noad>),
    Style { style: i64, tag: Tag },
    Choice(Box<ChoiceItem>),
    Node(Node),
}

impl MItem {
    pub fn type_code(&self) -> u8 {
        match self {
            MItem::Noad(n) => n.kind,
            MItem::Style { .. } => STYLE_NODE,
            MItem::Choice(_) => CHOICE_NODE,
            MItem::Node(n) => n.type_code(),
        }
    }

    pub fn noad(&self) -> Option<&Noad> {
        match self {
            MItem::Noad(n) => Some(n),
            _ => None,
        }
    }

    pub fn noad_mut(&mut self) -> Option<&mut Noad> {
        match self {
            MItem::Noad(n) => Some(n),
            _ => None,
        }
    }
}

pub fn empty_field() -> Field {
    Field::default()
}

pub fn char_field(fam: i64, ch: i64) -> Field {
    Field {
        math_type: MATH_CHAR,
        fam,
        ch,
        ..Field::default()
    }
}

pub fn mlist_field(list: Vec<MItem>) -> Field {
    Field {
        math_type: SUB_MLIST,
        list: Some(list),
        ..Field::default()
    }
}

pub fn box_field(b: BoxNode) -> Field {
    Field {
        math_type: SUB_BOX,
        boxed: Some(Box::new(b)),
        ..Field::default()
    }
}

pub fn new_noad(kind: u8, tag: Tag) -> Noad {
    Noad {
        kind,
        subtype: NORMAL,
        tag,
        ..Noad::default()
    }
}

pub fn is_noad(code: u8) -> bool {
    (ORD_NOAD..=RIGHT_NOAD).contains(&code)
}

// subsidiary styles (tex.web 702)
pub fn cramped_style(c: i64) -> i64 {
    2 * div(c, 2) + CRAMPED
}
pub fn sub_style(c: i64) -> i64 {
    2 * div(c, 4) + SCRIPT_STYLE + CRAMPED
}
pub fn sup_style(c: i64) -> i64 {
    2 * div(c, 4) + SCRIPT_STYLE + (c % 2)
}
pub fn num_style(c: i64) -> i64 {
    c + 2 - 2 * div(c, 6)
}
pub fn denom_style(c: i64) -> i64 {
    2 * div(c, 2) + CRAMPED + 2 - 2 * div(c, 6)
}
