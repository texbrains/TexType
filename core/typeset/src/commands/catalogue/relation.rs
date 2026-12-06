//! The catalogue rows of the entries first shown in the toolbar's tab of relations.

use crate::commands::{row, Editor, Tab};

/// `=`
pub const EQUAL: &[Editor] =
    &[row(Tab::Relation, 100, "等于", "Equals", &["equal", "等于"]).id("equal")];

/// `ne`
pub const NEQ: &[Editor] = &[row(
    Tab::Relation,
    96,
    "不等于",
    "Not equal",
    &["not equal", "不等于"],
)
.command(r"\neq")];

/// `approx`
pub const APPROX: &[Editor] = &[row(
    Tab::Relation,
    92,
    "约等于",
    "Approximately",
    &["approximately", "约等于", "近似"],
)];

/// `le`
pub const LEQ: &[Editor] = &[row(
    Tab::Relation,
    90,
    "小于等于",
    "Less or equal",
    &["less equal", "小于等于"],
)
.command(r"\leq")];

/// `ge`
pub const GEQ: &[Editor] = &[row(
    Tab::Relation,
    90,
    "大于等于",
    "Greater or equal",
    &["greater equal", "大于等于"],
)
.command(r"\geq")];

/// `propto`
pub const PROPTO: &[Editor] = &[row(
    Tab::Relation,
    82,
    "正比于",
    "Proportional to",
    &["proportional", "正比"],
)];

/// `times`
pub const TIMES: &[Editor] = &[
    row(
        Tab::Relation,
        98,
        "乘号",
        "Multiplication",
        &["times", "multiply", "multiplication", "乘号", "乘法"],
    ),
    row(
        Tab::Matrix,
        83,
        "叉积",
        "Cross product",
        &["cross product", "叉积", "外积"],
    )
    .id("crossproduct"),
];

/// `div`
pub const DIV: &[Editor] = &[row(
    Tab::Relation,
    97,
    "除号",
    "Division",
    &["divide", "division", "除号", "除法"],
)];

/// `pm`
pub const PLUSMINUS: &[Editor] = &[row(
    Tab::Relation,
    94,
    "正负号",
    "Plus-minus",
    &["plus minus", "pm", "正负", "加减"],
)
.id("plusminus")];

/// `mp`
pub const MINUSPLUS: &[Editor] = &[row(
    Tab::Relation,
    86,
    "负正号",
    "Minus-plus",
    &["minus plus", "mp", "负正", "减加"],
)
.id("minusplus")];

/// `circ`
pub const CIRC: &[Editor] = &[row(
    Tab::Relation,
    78,
    "小圆运算符",
    "Circle operator",
    &["circle operator", "circ", "圆", "复合"],
)];

/// `bullet`
pub const BULLET: &[Editor] = &[row(
    Tab::Relation,
    72,
    "实心点",
    "Bullet operator",
    &["bullet", "实心点", "运算符"],
)];

/// `star`
pub const STAR: &[Editor] = &[row(
    Tab::Relation,
    70,
    "星号运算符",
    "Star operator",
    &["star", "星号", "运算符"],
)];

/// `diamond`
pub const DIAMOND: &[Editor] = &[row(
    Tab::Relation,
    68,
    "菱形运算符",
    "Diamond operator",
    &["diamond", "菱形", "运算符"],
)];

/// `angle`
pub const ANGLE: &[Editor] = &[row(
    Tab::Relation,
    88,
    "角",
    "Angle",
    &["angle", "角", "几何"],
)];

/// `measuredangle`
pub const MEASUREDANGLE: &[Editor] = &[row(
    Tab::Relation,
    78,
    "带弧角",
    "Measured angle",
    &["measured angle", "角", "几何", "角度"],
)];

/// `sphericalangle`
pub const SPHERICALANGLE: &[Editor] = &[row(
    Tab::Relation,
    72,
    "球面角",
    "Spherical angle",
    &["spherical angle", "球面角", "几何"],
)];

/// `triangle`
pub const TRIANGLE: &[Editor] = &[row(
    Tab::Relation,
    80,
    "三角形",
    "Triangle",
    &["triangle", "三角形", "几何"],
)];

/// `therefore`
pub const THEREFORE: &[Editor] = &[row(
    Tab::Relation,
    76,
    "所以",
    "Therefore",
    &["therefore", "所以", "因此", "逻辑"],
)];

/// `because`
pub const BECAUSE: &[Editor] = &[row(
    Tab::Relation,
    75,
    "因为",
    "Because",
    &["because", "因为", "逻辑"],
)];

/// `varparallel`
pub const CORE_ALIAS_VARPARALLEL: &[Editor] = &[row(
    Tab::Relation,
    74,
    "斜平行关系",
    "Slanted parallel relation",
    &[
        "varparallel",
        "平行",
        "斜平行",
        "parallel",
        "txfonts",
        "pxfonts",
    ],
)
.preview(r"a\varparallel b")
.id("core-alias-varparallel")];

/// `parallelslant`
pub const CORE_ALIAS_PARALLELSLANT: &[Editor] = &[row(
    Tab::Relation,
    72,
    "斜平行关系",
    "Slanted parallel relation",
    &["parallelslant", "平行", "斜平行", "parallel", "fourier"],
)
.preview(r"a\parallelslant b")
.id("core-alias-parallelslant")];

/// `shortparallel`
pub const CORE_SHORTPARALLEL: &[Editor] = &[row(
    Tab::Relation,
    70,
    "短平行关系",
    "Short parallel relation",
    &["shortparallel", "短平行", "AMS", "parallel"],
)
.preview(r"a\shortparallel b")
.id("core-shortparallel")];

/// `nshortparallel`
pub const CORE_NSHORTPARALLEL: &[Editor] = &[row(
    Tab::Relation,
    68,
    "短不平行关系",
    "Short not-parallel relation",
    &["nshortparallel", "短不平行", "AMS", "parallel"],
)
.preview(r"a\nshortparallel b")
.id("core-nshortparallel")];

/// `mathrel`
pub const CORE_MATHREL: &[Editor] = &[row(
    Tab::Relation,
    65,
    "关系类分组",
    "Relation atom group",
    &["mathrel", "关系", "atom class", "relation"],
)
.template(r"\mathrel{\placeholder{}}")
.preview(r"a\mathrel{⫽}b")
.id("core-mathrel")];

/// `pod`
pub const CORE_POD: &[Editor] = &[row(
    Tab::Relation,
    68,
    "同余括号",
    "Modulo parenthesis",
    &["pod", "amsmath", "同余", "模"],
)
.template(r"\pod{\placeholder{}}")
.preview(r"\quad(n)")
.id("core-pod")];

/// `<`
pub const LT: &[Editor] = &[row(Tab::Relation, 92, "小于", "Less than", &[]).id("lt")];

/// `>`
pub const GT: &[Editor] = &[row(Tab::Relation, 92, "大于", "Greater than", &[]).id("gt")];

/// `equiv`
pub const EQUIV: &[Editor] = &[row(Tab::Relation, 88, "恒等于", "Equivalent", &[])];

/// `sim`
pub const SIM: &[Editor] = &[row(Tab::Relation, 82, "相似（∼）", "Similar (∼)", &[])];

/// `backsim`
pub const BACKSIM: &[Editor] = &[row(
    Tab::Relation,
    81,
    "相似（∽）",
    "Similar (∽)",
    &[
        "similar",
        "reversed tilde",
        "相似",
        "相似于",
        "三角形相似",
        "∽",
    ],
)];

/// `simeq`
pub const SIMEQ: &[Editor] = &[row(
    Tab::Relation,
    80,
    "渐近相等",
    "Asymptotically equal",
    &[],
)];

/// `cong`
pub const CONG: &[Editor] = &[row(Tab::Relation, 78, "全等（≅）", "Congruent (≅)", &[])];

/// `backcong`
pub const BACKCONG: &[Editor] = &[row(
    Tab::Relation,
    79,
    "全等（≌）",
    "Congruent (≌)",
    &[
        "congruent",
        "all equal to",
        "全等",
        "全等于",
        "三角形全等",
        "≌",
    ],
)];

/// `ll`
pub const LL: &[Editor] = &[row(Tab::Relation, 82, "远小于", "Much less", &[])];

/// `gg`
pub const GG: &[Editor] = &[row(Tab::Relation, 82, "远大于", "Much greater", &[])];

/// `parallel`
pub const PARALLEL: &[Editor] = &[row(Tab::Relation, 79, "平行", "Parallel", &[])];

/// `perp`
pub const PERP: &[Editor] = &[row(Tab::Relation, 81, "垂直", "Perpendicular", &[])];

/// `mid`
pub const MID: &[Editor] = &[row(Tab::Relation, 74, "整除", "Divides", &[])];

/// `nmid`
pub const NMID: &[Editor] = &[row(Tab::Relation, 72, "不整除", "Does not divide", &[])];

/// `prec`
pub const PREC: &[Editor] = &[row(Tab::Relation, 68, "先于", "Precedes", &[])];

/// `succ`
pub const SUCC: &[Editor] = &[row(Tab::Relation, 68, "后于", "Succeeds", &[])];

/// `leqq`
pub const LEQQ: &[Editor] = &[row(
    Tab::Relation,
    77,
    "双线小于等于",
    "Less than or equal (double)",
    &[],
)];

/// `geqq`
pub const GEQQ: &[Editor] = &[row(
    Tab::Relation,
    77,
    "双线大于等于",
    "Greater than or equal (double)",
    &[],
)];

/// `lneq`
pub const LNEQ: &[Editor] = &[row(
    Tab::Relation,
    75,
    "小于但不等于",
    "Less than but not equal",
    &[],
)];

/// `gneq`
pub const GNEQ: &[Editor] = &[row(
    Tab::Relation,
    75,
    "大于但不等于",
    "Greater than but not equal",
    &[],
)];

/// `lesssim`
pub const LESSSIM: &[Editor] = &[row(
    Tab::Relation,
    74,
    "小于或近似",
    "Less than or similar",
    &[],
)];

/// `gtrsim`
pub const GTRSIM: &[Editor] = &[row(
    Tab::Relation,
    74,
    "大于或近似",
    "Greater than or similar",
    &[],
)];

/// `lessapprox`
pub const LESSAPPROX: &[Editor] = &[row(
    Tab::Relation,
    73,
    "小于或约等于",
    "Less than or approximately equal",
    &[],
)];

/// `gtrapprox`
pub const GTRAPPROX: &[Editor] = &[row(
    Tab::Relation,
    73,
    "大于或约等于",
    "Greater than or approximately equal",
    &[],
)];

/// `preceq`
pub const PRECEQ: &[Editor] = &[row(
    Tab::Relation,
    72,
    "先于或等于",
    "Precedes or equals",
    &[],
)];

/// `succeq`
pub const SUCCEQ: &[Editor] = &[row(
    Tab::Relation,
    72,
    "后于或等于",
    "Succeeds or equals",
    &[],
)];

/// `asymp`
pub const ASYMP: &[Editor] = &[row(
    Tab::Relation,
    76,
    "渐近等价",
    "Asymptotically equivalent",
    &[],
)];

/// `doteq`
pub const DOTEQ: &[Editor] = &[row(Tab::Relation, 71, "点等号", "Dotted equals", &[])];

/// `triangleq`
pub const TRIANGLEQ: &[Editor] = &[row(Tab::Relation, 78, "定义等号", "Defined as", &[])];

/// `models`
pub const MODELS: &[Editor] = &[row(Tab::Relation, 74, "满足", "Models", &[])];

/// `vdash`
pub const VDASH: &[Editor] = &[row(Tab::Relation, 73, "可推出", "Proves", &[])];

/// `dashv`
pub const DASHV: &[Editor] = &[row(Tab::Relation, 67, "反向推出", "Reverse turnstile", &[])];

/// `bowtie`
pub const BOWTIE: &[Editor] = &[row(Tab::Relation, 66, "蝴蝶结关系", "Bowtie relation", &[])];

/// `smile`
pub const SMILE: &[Editor] = &[row(Tab::Relation, 64, "微笑关系", "Smile relation", &[])];

/// `frown`
pub const FROWN: &[Editor] = &[row(Tab::Relation, 64, "皱眉关系", "Frown relation", &[])];
