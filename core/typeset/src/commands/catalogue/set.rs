//! The catalogue rows of the entries first shown in the toolbar's tab of sets and logic.

use crate::commands::{row, Editor, Tab};

/// `in`
pub const IN: &[Editor] = &[row(
    Tab::Set,
    100,
    "属于",
    "Element of",
    &["element", "属于"],
)];

/// `notin`
pub const NOTIN: &[Editor] = &[row(
    Tab::Set,
    92,
    "不属于",
    "Not an element",
    &["not element", "不属于"],
)];

/// `subset`
pub const SUBSET: &[Editor] = &[row(Tab::Set, 90, "真子集", "Subset", &["subset", "子集"])];

/// `cup`
pub const CUP: &[Editor] = &[row(Tab::Set, 88, "并集", "Union", &["union", "并集"])];

/// `cap`
pub const CAP: &[Editor] = &[row(
    Tab::Set,
    88,
    "交集",
    "Intersection",
    &["intersection", "交集"],
)];

/// `forall`
pub const FORALL: &[Editor] = &[row(
    Tab::Set,
    86,
    "任意",
    "For all",
    &["for all", "任意", "所有"],
)];

/// `exists`
pub const EXISTS: &[Editor] = &[row(Tab::Set, 84, "存在", "Exists", &["exists", "存在"])];

/// `ni`
pub const NI: &[Editor] = &[row(
    Tab::Set,
    82,
    "包含元素",
    "Contains as member",
    &["contains member", "owns", "包含元素", "集合"],
)];

/// `varnothing`
pub const VARNOTHING: &[Editor] = &[row(
    Tab::Set,
    80,
    "变体空集",
    "Variant empty set",
    &["varnothing", "空集", "集合"],
)];

/// `subsetneq`
pub const SUBSETNEQ: &[Editor] = &[row(
    Tab::Set,
    78,
    "真子集且不等",
    "Proper subset",
    &["proper subset", "真子集", "集合"],
)];

/// `supsetneq`
pub const SUPSETNEQ: &[Editor] = &[row(
    Tab::Set,
    78,
    "真超集且不等",
    "Proper superset",
    &["proper superset", "真超集", "集合"],
)];

/// `top`
pub const TOP: &[Editor] = &[row(
    Tab::Set,
    72,
    "逻辑真",
    "Logical true",
    &["top", "true", "逻辑真", "真值"],
)];

/// `bot`
pub const BOT: &[Editor] = &[row(
    Tab::Set,
    72,
    "逻辑假",
    "Logical false",
    &["bottom", "false", "逻辑假", "假值"],
)];

/// `subseteq`
pub const SUBSETEQ: &[Editor] = &[row(Tab::Set, 88, "子集或相等", "Subset or equal", &[])];

/// `supset`
pub const SUPSET: &[Editor] = &[row(Tab::Set, 86, "真超集", "Superset", &[])];

/// `supseteq`
pub const SUPSETEQ: &[Editor] = &[row(Tab::Set, 84, "超集或相等", "Superset or equal", &[])];

/// `emptyset`
pub const EMPTYSET: &[Editor] = &[row(Tab::Set, 90, "空集", "Empty set", &[])];

/// `setminus`
pub const SETMINUS: &[Editor] = &[row(Tab::Set, 82, "差集", "Set difference", &[])];

/// `land`
pub const LAND: &[Editor] = &[row(Tab::Set, 86, "逻辑与", "Logical and", &[])];

/// `lor`
pub const LOR: &[Editor] = &[row(Tab::Set, 86, "逻辑或", "Logical or", &[])];

/// `lnot`
pub const NEG: &[Editor] = &[row(Tab::Set, 84, "逻辑非", "Logical not", &[]).command(r"\neg")];
