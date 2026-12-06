//! The catalogue rows of the entries first shown in the toolbar's tab of the common tab.

use crate::commands::{row, Editor, Tab};

/// `sslash`
pub const CORE_ALIAS_SSLASH: &[Editor] = &[row(
    Tab::Common,
    66,
    "双斜线运算符",
    "Double solidus operator",
    &["sslash", "双斜线", "double solidus", "unicode-math"],
)
.preview(r"a\sslash b")
.id("core-alias-sslash")];

/// `dots`
pub const CORE_ALIAS_DOTS: &[Editor] = &[row(
    Tab::Common,
    96,
    "省略号",
    "Contextual ellipsis",
    &["dots", "ellipsis", "省略号", "ellipsis", "amsmath"],
)
.preview(r"\ldots")
.id("core-alias-dots")];

/// `dotsc`
pub const CORE_ALIAS_DOTSC: &[Editor] = &[row(
    Tab::Common,
    82,
    "逗号省略号",
    "Comma ellipsis",
    &["dotsc", "省略号", "comma ellipsis", "amsmath"],
)
.preview(r"\ldots")
.id("core-alias-dotsc")];

/// `dotso`
pub const CORE_ALIAS_DOTSO: &[Editor] = &[row(
    Tab::Common,
    80,
    "普通省略号",
    "Other ellipsis",
    &["dotso", "省略号", "ellipsis", "amsmath"],
)
.preview(r"\ldots")
.id("core-alias-dotso")];

/// `dotsb`
pub const CORE_ALIAS_DOTSB: &[Editor] = &[row(
    Tab::Common,
    82,
    "二元运算省略号",
    "Binary-operator ellipsis",
    &["dotsb", "省略号", "binary ellipsis", "amsmath"],
)
.preview(r"\cdots")
.id("core-alias-dotsb")];

/// `dotsm`
pub const CORE_ALIAS_DOTSM: &[Editor] = &[row(
    Tab::Common,
    81,
    "乘法省略号",
    "Multiplication ellipsis",
    &["dotsm", "省略号", "multiplication ellipsis", "amsmath"],
)
.preview(r"\cdots")
.id("core-alias-dotsm")];

/// `dotsi`
pub const CORE_ALIAS_DOTSI: &[Editor] = &[row(
    Tab::Common,
    81,
    "积分省略号",
    "Integral ellipsis",
    &["dotsi", "省略号", "integral ellipsis", "amsmath"],
)
.preview(r"\cdots")
.id("core-alias-dotsi")];

/// `qed`
pub const CORE_ALIAS_QED: &[Editor] = &[row(
    Tab::Common,
    72,
    "证毕符号",
    "QED symbol",
    &["qed", "证毕", "proof", "amsthm"],
)
.preview(r"\square")
.id("core-alias-qed")];

/// `qedsymbol`
pub const CORE_ALIAS_QEDSYMBOL: &[Editor] = &[row(
    Tab::Common,
    70,
    "证毕符号",
    "QED symbol",
    &["qedsymbol", "证毕", "proof", "amsthm"],
)
.preview(r"\square")
.id("core-alias-qedsymbol")];

/// `diagdown`
pub const CORE_ALIAS_DIAGDOWN: &[Editor] = &[row(
    Tab::Common,
    68,
    "下降对角线",
    "Diagonal down",
    &["diagdown", "对角线", "diagonal", "amssymb"],
)
.preview(r"\backslash")
.id("core-alias-diagdown")];

/// `thinspace`
pub const CORE_ALIAS_THINSPACE: &[Editor] = &[row(
    Tab::Common,
    64,
    "细空格",
    "Thin space",
    &["thinspace", "空格", "spacing", "amsmath"],
)
.preview(r"A\,B")
.id("core-alias-thinspace")];

/// `negthinspace`
pub const CORE_ALIAS_NEGTHINSPACE: &[Editor] = &[row(
    Tab::Common,
    62,
    "负细空格",
    "Negative thin space",
    &["negthinspace", "空格", "spacing", "amsmath"],
)
.preview(r"A\!B")
.id("core-alias-negthinspace")];

/// `medspace`
pub const CORE_ALIAS_MEDSPACE: &[Editor] = &[row(
    Tab::Common,
    62,
    "中空格",
    "Medium space",
    &["medspace", "空格", "spacing", "amsmath"],
)
.preview(r"A\:B")
.id("core-alias-medspace")];

/// `negmedspace`
pub const CORE_ALIAS_NEGMEDSPACE: &[Editor] = &[row(
    Tab::Common,
    60,
    "负中空格",
    "Negative medium space",
    &["negmedspace", "空格", "spacing", "amsmath"],
)
.preview(r"A\mkern-4mu B")
.id("core-alias-negmedspace")];

/// `thickspace`
pub const CORE_ALIAS_THICKSPACE: &[Editor] = &[row(
    Tab::Common,
    62,
    "宽空格",
    "Thick space",
    &["thickspace", "空格", "spacing", "amsmath"],
)
.preview(r"A\;B")
.id("core-alias-thickspace")];

/// `negthickspace`
pub const CORE_ALIAS_NEGTHICKSPACE: &[Editor] = &[row(
    Tab::Common,
    60,
    "负宽空格",
    "Negative thick space",
    &["negthickspace", "空格", "spacing", "amsmath"],
)
.preview(r"A\mkern-5mu B")
.id("core-alias-negthickspace")];

/// `quad`
pub const QUAD_SPACE: &[Editor] = &[row(
    Tab::Common,
    66,
    "一字宽空格",
    "Quad space",
    &["quad", "空格", "spacing"],
)
.preview(r"A\quad B")
.id("quad-space")];

/// `qquad`
pub const QQUAD_SPACE: &[Editor] = &[row(
    Tab::Common,
    64,
    "双字宽空格",
    "Double quad space",
    &["qquad", "空格", "spacing"],
)
.preview(r"A\qquad B")
.id("qquad-space")];
