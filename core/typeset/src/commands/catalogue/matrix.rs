//! The catalogue rows of the entries first shown in the toolbar's tab of matrices.

use crate::commands::{row, Editor, Tab};

/// `bmatrix`
pub const MATRIX2: &[Editor] = &[row(Tab::Matrix, 100, "2×2 方括号矩阵", "2×2 matrix", &["matrix", "bmatrix", "矩阵", "方阵"]).command(r"\begin{bmatrix}").template(r"\begin{bmatrix}\placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{}\end{bmatrix}").preview(r"\begin{bmatrix}a&b\\c&d\end{bmatrix}").id("matrix2"), row(Tab::Matrix, 90, "3×3 方括号矩阵", "3×3 matrix", &["matrix", "bmatrix", "矩阵", "三阶矩阵"]).command(r"\begin{bmatrix}").template(r"\begin{bmatrix}\placeholder{} & \placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{} & \placeholder{}\end{bmatrix}").preview(r"\begin{bmatrix}a&b&c\\d&e&f\\g&h&i\end{bmatrix}").id("matrix3"), row(Tab::Matrix, 86, "行向量", "Row vector", &["row vector", "行向量"]).command(r"\begin{bmatrix}").template(r"\begin{bmatrix}\placeholder{} & \placeholder{} & \placeholder{}\end{bmatrix}").preview(r"\begin{bmatrix}a&b&c\end{bmatrix}").id("rowvector"), row(Tab::Matrix, 86, "列向量", "Column vector", &["column vector", "列向量"]).command(r"\begin{bmatrix}").template(r"\begin{bmatrix}\placeholder{} \\ \placeholder{} \\ \placeholder{}\end{bmatrix}").preview(r"\begin{bmatrix}a\\b\\c\end{bmatrix}").id("colvector"), row(Tab::Matrix, 75, "省略号矩阵", "Matrix with dots", &["省略号矩阵", "Matrix with dots"]).command(r"\begin{bmatrix}").template(r"\begin{bmatrix}\placeholder{}&\cdots&\placeholder{}\\\vdots&\ddots&\vdots\\\placeholder{}&\cdots&\placeholder{}\end{bmatrix}").id("matrix-dots").variant(), row(Tab::Matrix, 76, "对角矩阵", "Diagonal matrix", &["对角矩阵", "Diagonal matrix"]).command(r"\begin{bmatrix}").template(r"\begin{bmatrix}\placeholder{}&0&\cdots\\0&\placeholder{}&\ddots\\\vdots&\ddots&\placeholder{}\end{bmatrix}").id("diagonal-matrix").variant(), row(Tab::Matrix, 73, "分块矩阵", "Block matrix", &["分块矩阵", "Block matrix"]).command(r"\begin{bmatrix}").template(r"\begin{bmatrix}\placeholder{}&\placeholder{}\\\placeholder{}&\placeholder{}\end{bmatrix}").id("block-matrix").variant()];

/// `pmatrix`
pub const PMATRIX2: &[Editor] = &[row(Tab::Matrix, 88, "圆括号矩阵", "Parenthesized matrix", &["pmatrix", "矩阵", "圆括号矩阵"]).command(r"\begin{pmatrix}").template(r"\begin{pmatrix}\placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{}\end{pmatrix}").preview(r"\begin{pmatrix}a&b\\c&d\end{pmatrix}").id("pmatrix2")];

/// `vmatrix`
pub const DETERMINANT: &[Editor] = &[row(Tab::Matrix, 87, "行列式", "Determinant", &["det", "determinant", "行列式"]).command(r"\begin{vmatrix}").template(r"\begin{vmatrix}\placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{}\end{vmatrix}").preview(r"\begin{vmatrix}a&b\\c&d\end{vmatrix}").id("determinant")];

/// `mathbf`
pub const BOLDSYMBOL: &[Editor] = &[
    row(
        Tab::Matrix,
        80,
        "粗正体字母",
        "Bold upright letters",
        &["mathbf", "bold upright", "黑体", "矩阵粗体", "字体"],
    )
    .template(r"\mathbf{\placeholder{}}")
    .preview(r"\mathbf{ABC}")
    .id("boldsymbol"),
    row(Tab::Physics, 88, "电场矢量", "Electric field", &[])
        .command(r"\mathbf{E}")
        .id("electric-field"),
    row(Tab::Physics, 88, "磁感应强度", "Magnetic field", &[])
        .command(r"\mathbf{B}")
        .id("magnetic-field"),
    row(Tab::Physics, 80, "电位移矢量", "Electric displacement", &[])
        .command(r"\mathbf{D}")
        .id("electric-displacement"),
    row(
        Tab::Physics,
        80,
        "磁场强度",
        "Magnetic field intensity",
        &[],
    )
    .command(r"\mathbf{H}")
    .id("magnetic-intensity"),
    row(Tab::Physics, 82, "电流密度", "Current density", &[])
        .command(r"\mathbf{J}")
        .id("current-density"),
];

/// `mathbb`
pub const BLACKBOARD_BOLD: &[Editor] = &[
    row(
        Tab::Matrix,
        84,
        "黑板粗体",
        "Blackboard bold",
        &["blackboard", "mathbb", "空心字", "双线体", "字体"],
    )
    .template(r"\mathbb{\placeholder{}}")
    .preview(r"\mathbb{ABC}")
    .id("blackboard-bold"),
    row(Tab::Set, 88, "自然数集", "Natural numbers", &[])
        .command(r"\mathbb{N}")
        .id("Nset"),
    row(Tab::Set, 88, "整数集", "Integers", &[])
        .command(r"\mathbb{Z}")
        .id("Zset"),
    row(Tab::Set, 86, "有理数集", "Rationals", &[])
        .command(r"\mathbb{Q}")
        .id("Qset"),
    row(Tab::Set, 92, "实数集", "Real numbers", &[])
        .command(r"\mathbb{R}")
        .id("Rset"),
    row(Tab::Set, 90, "复数集", "Complex numbers", &[])
        .command(r"\mathbb{C}")
        .id("Cset"),
];

/// `mathit`
pub const MATH_ITALIC: &[Editor] = &[row(
    Tab::Matrix,
    76,
    "数学斜体",
    "Math italic",
    &["italic", "mathit", "斜体", "字体"],
)
.template(r"\mathit{\placeholder{}}")
.preview(r"\mathit{ABC}")
.id("math-italic")];

/// `mathrm`
pub const MATH_ROMAN: &[Editor] = &[
    row(
        Tab::Matrix,
        78,
        "数学正体",
        "Math roman",
        &["roman", "mathrm", "正体", "罗马体", "字体"],
    )
    .template(r"\mathrm{\placeholder{}}")
    .preview(r"\mathrm{ABC}")
    .id("math-roman"),
    row(
        Tab::Physics,
        96,
        "微分元",
        "Differential",
        &["differential", "微分", "微分元"],
    )
    .command(r"\mathrm{d}")
    .template(r"\mathrm{d}\placeholder{}")
    .preview(r"\mathrm{d}x")
    .id("dd"),
    row(Tab::Physics, 76, "虚数单位", "Imaginary unit", &[])
        .command(r"\mathrm{i}")
        .id("imaginary-unit"),
    row(Tab::Physics, 76, "自然常数", "Euler's number", &[])
        .command(r"\mathrm{e}")
        .id("euler-number"),
];

/// `mathsf`
pub const MATH_SANS: &[Editor] = &[row(
    Tab::Matrix,
    70,
    "数学无衬线体",
    "Math sans serif",
    &["sans", "mathsf", "无衬线", "字体"],
)
.template(r"\mathsf{\placeholder{}}")
.preview(r"\mathsf{ABC}")
.id("math-sans")];

/// `mathtt`
pub const MATH_TYPEWRITER: &[Editor] = &[row(
    Tab::Matrix,
    68,
    "数学等宽体",
    "Math typewriter",
    &["typewriter", "mathtt", "等宽体", "打字机体", "字体"],
)
.template(r"\mathtt{\placeholder{}}")
.preview(r"\mathtt{ABC}")
.id("math-typewriter")];

/// `mathcal`
pub const MATH_CALLIGRAPHIC: &[Editor] = &[
    row(
        Tab::Matrix,
        74,
        "大写数学花体",
        "Uppercase calligraphic",
        &["calligraphic", "mathcal", "大写花体", "书法体", "字体"],
    )
    .template(r"\mathcal{\placeholder{}}")
    .preview(r"\mathcal{ABC}")
    .id("math-calligraphic"),
    row(
        Tab::Physics,
        75,
        "时间序算符",
        "Time ordering",
        &["time ordering", "时间序", "量子场论"],
    )
    .command(r"\mathcal{T}")
    .template(r"\mathcal{T}\left\{\placeholder{}\right\}")
    .preview(r"\mathcal{T}\{A(t)B(t')\}")
    .id("time-ordering"),
];

/// `mathscr`
pub const MATH_SCRIPT: &[Editor] = &[row(
    Tab::Matrix,
    75,
    "手写花体",
    "Math script",
    &["script", "mathscr", "小写花体", "手写体", "字体"],
)
.template(r"\mathscr{\placeholder{}}")
.preview(r"\mathscr{gG}")
.id("math-script")];

/// `mathfrak`
pub const MATH_FRAKTUR: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "数学哥特体",
    "Math Fraktur",
    &["fraktur", "mathfrak", "哥特体", "字体"],
)
.template(r"\mathfrak{\placeholder{}}")
.preview(r"\mathfrak{ABC}")
.id("math-fraktur")];

/// `boldsymbol`
pub const BOLD_SYMBOL: &[Editor] = &[
    row(
        Tab::Matrix,
        75,
        "粗体符号",
        "Bold symbol",
        &["bold symbol", "boldsymbol", "粗体希腊字母", "字体"],
    )
    .template(r"\boldsymbol{\placeholder{}}")
    .preview(r"\boldsymbol{\alpha A}")
    .id("bold-symbol"),
    row(Tab::Physics, 83, "泡利矩阵矢量", "Pauli vector", &[])
        .command(r"\boldsymbol{\sigma}")
        .id("pauli-vector"),
];

/// `bm`
pub const BM_BOLD_SYMBOL: &[Editor] = &[row(
    Tab::Matrix,
    84,
    "数学粗体",
    "Bold math",
    &[
        "bold",
        "bm",
        "bold math italic",
        "粗体",
        "粗斜体",
        "粗体希腊字母",
        "字体",
    ],
)
.template(r"\bm{\placeholder{}}")
.preview(r"\bm{\alpha A}")
.id("bm-bold-symbol")];

/// `mathbfit`
pub const MATH_BOLD_ITALIC: &[Editor] = &[row(
    Tab::Matrix,
    73,
    "数学粗斜体",
    "Bold italic math",
    &["bold italic", "mathbfit", "粗斜体", "字体"],
)
.template(r"\mathbfit{\placeholder{}}")
.preview(r"\mathbfit{ABC}")
.id("math-bold-italic")];

/// `mathnormal`
pub const MATH_NORMAL: &[Editor] = &[row(
    Tab::Matrix,
    64,
    "默认数学字体",
    "Normal math",
    &["normal math", "mathnormal", "默认字体", "字体"],
)
.template(r"\mathnormal{\placeholder{}}")
.preview(r"\mathnormal{ABC}")
.id("math-normal")];

/// `mathop`
pub const MATH_OPERATOR: &[Editor] = &[row(
    Tab::Matrix,
    66,
    "自定义算子",
    "Math operator",
    &["operator", "mathop", "算子", "运算符"],
)
.template(r"\mathop{\placeholder{}}")
.preview(r"\mathop{f(x)}")
.id("math-operator")];

/// `symup`
pub const SYM_UP: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 数学正体",
    "Unicode math upright",
    &["symup", "正体", "unicode math", "字体"],
)
.template(r"\symup{\placeholder{}}")
.preview(r"\symup{ABC}")
.id("sym-up")];

/// `symit`
pub const SYM_IT: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 数学斜体",
    "Unicode math italic",
    &["symit", "斜体", "unicode math", "字体"],
)
.template(r"\symit{\placeholder{}}")
.preview(r"\symit{ABC}")
.id("sym-it")];

/// `symbf`
pub const SYM_BF: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 数学粗体",
    "Unicode math bold",
    &["symbf", "粗体", "unicode math", "字体"],
)
.template(r"\symbf{\placeholder{}}")
.preview(r"\symbf{ABC}")
.id("sym-bf")];

/// `symbfup`
pub const SYM_BFUP: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 粗正体",
    "Unicode bold upright",
    &["symbfup", "粗正体", "unicode math", "字体"],
)
.template(r"\symbfup{\placeholder{}}")
.preview(r"\symbfup{ABC}")
.id("sym-bfup")];

/// `symbfit`
pub const SYM_BFIT: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 数学粗斜体",
    "Unicode bold italic",
    &["symbfit", "simbfit", "粗斜体", "unicode math", "字体"],
)
.template(r"\symbfit{\placeholder{}}")
.preview(r"\symbfit{ABC\alpha}")
.id("sym-bfit")];

/// `simbfit`
pub const SYM_BFIT_TYPO: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "粗斜体输入别名",
    "Bold italic input alias",
    &["simbfit", "粗斜体", "输入别名", "字体"],
)
.template(r"\symbfit{\placeholder{}}")
.preview(r"\symbfit{ABC\alpha}")
.id("sym-bfit-typo")];

/// `symbb`
pub const SYM_BB: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 黑板粗体",
    "Unicode double struck",
    &["symbb", "黑板粗体", "双线体", "unicode math"],
)
.template(r"\symbb{\placeholder{}}")
.preview(r"\symbb{ABC}")
.id("sym-bb")];

/// `symcal`
pub const SYM_CAL: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 花体",
    "Unicode calligraphic",
    &["symcal", "花体", "unicode math"],
)
.template(r"\symcal{\placeholder{}}")
.preview(r"\symcal{ABC}")
.id("sym-cal")];

/// `symbfcal`
pub const SYM_BFCAL: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 粗花体",
    "Unicode bold calligraphic",
    &["symbfcal", "粗花体", "unicode math"],
)
.template(r"\symbfcal{\placeholder{}}")
.preview(r"\symbfcal{ABC}")
.id("sym-bfcal")];

/// `symscr`
pub const SYM_SCR: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 手写体",
    "Unicode script",
    &["symscr", "手写体", "unicode math"],
)
.template(r"\symscr{\placeholder{}}")
.preview(r"\symscr{gG}")
.id("sym-scr")];

/// `symbfscr`
pub const SYM_BFSCR: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 粗手写体",
    "Unicode bold script",
    &["symbfscr", "粗手写体", "unicode math"],
)
.template(r"\symbfscr{\placeholder{}}")
.preview(r"\symbfscr{gG}")
.id("sym-bfscr")];

/// `symfrak`
pub const SYM_FRAK: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 哥特体",
    "Unicode Fraktur",
    &["symfrak", "哥特体", "unicode math"],
)
.template(r"\symfrak{\placeholder{}}")
.preview(r"\symfrak{ABC}")
.id("sym-frak")];

/// `symbffrak`
pub const SYM_BFFRAK: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 粗哥特体",
    "Unicode bold Fraktur",
    &["symbffrak", "粗哥特体", "unicode math"],
)
.template(r"\symbffrak{\placeholder{}}")
.preview(r"\symbffrak{ABC}")
.id("sym-bffrak")];

/// `symsfup`
pub const SYM_SFUP: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 无衬线正体",
    "Unicode sans upright",
    &["symsfup", "无衬线", "unicode math"],
)
.template(r"\symsfup{\placeholder{}}")
.preview(r"\symsfup{ABC}")
.id("sym-sfup")];

/// `symsfit`
pub const SYM_SFIT: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 无衬线斜体",
    "Unicode sans italic",
    &["symsfit", "无衬线斜体", "unicode math"],
)
.template(r"\symsfit{\placeholder{}}")
.preview(r"\symsfit{ABC}")
.id("sym-sfit")];

/// `symbfsfup`
pub const SYM_BFSFUP: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 无衬线粗正体",
    "Unicode sans bold upright",
    &["symbfsfup", "无衬线粗体", "unicode math"],
)
.template(r"\symbfsfup{\placeholder{}}")
.preview(r"\symbfsfup{ABC}")
.id("sym-bfsfup")];

/// `symbfsfit`
pub const SYM_BFSFIT: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 无衬线粗斜体",
    "Unicode sans bold italic",
    &["symbfsfit", "无衬线粗斜体", "unicode math"],
)
.template(r"\symbfsfit{\placeholder{}}")
.preview(r"\symbfsfit{ABC}")
.id("sym-bfsfit")];

/// `symtt`
pub const SYM_TT: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "Unicode 等宽体",
    "Unicode typewriter",
    &["symtt", "等宽体", "unicode math"],
)
.template(r"\symtt{\placeholder{}}")
.preview(r"\symtt{ABC}")
.id("sym-tt")];

/// `bf`
pub const LEGACY_BF: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "旧式粗正体",
    "Legacy bold upright",
    &["bf", "旧式", "粗体", "字体"],
)
.template(r"\mathbf{\placeholder{}}")
.preview(r"\mathbf{ABC}")
.id("legacy-bf")];

/// `bfseries`
pub const LEGACY_BFSERIES: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "粗体声明",
    "Bold series",
    &["bfseries", "粗体声明", "字体"],
)
.template(r"\mathbf{\placeholder{}}")
.preview(r"\mathbf{ABC}")
.id("legacy-bfseries")];

/// `it`
pub const LEGACY_IT: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "旧式斜体",
    "Legacy italic",
    &["it", "旧式", "斜体", "字体"],
)
.template(r"\mathit{\placeholder{}}")
.preview(r"\mathit{ABC}")
.id("legacy-it")];

/// `rm`
pub const LEGACY_RM: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "旧式正体",
    "Legacy roman",
    &["rm", "旧式", "正体", "字体"],
)
.template(r"\mathrm{\placeholder{}}")
.preview(r"\mathrm{ABC}")
.id("legacy-rm")];

/// `sf`
pub const LEGACY_SF: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "旧式无衬线体",
    "Legacy sans",
    &["sf", "旧式", "无衬线", "字体"],
)
.template(r"\mathsf{\placeholder{}}")
.preview(r"\mathsf{ABC}")
.id("legacy-sf")];

/// `tt`
pub const LEGACY_TT: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "旧式等宽体",
    "Legacy typewriter",
    &["tt", "旧式", "等宽体", "字体"],
)
.template(r"\mathtt{\placeholder{}}")
.preview(r"\mathtt{ABC}")
.id("legacy-tt")];

/// `cal`
pub const LEGACY_CAL: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "旧式花体",
    "Legacy calligraphic",
    &["cal", "旧式", "花体", "字体"],
)
.template(r"\mathcal{\placeholder{}}")
.preview(r"\mathcal{ABC}")
.id("legacy-cal")];

/// `Bbb`
pub const LEGACY_BBB: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "黑板粗体简称",
    "Blackboard bold alias",
    &["Bbb", "简称", "黑板粗体", "字体"],
)
.template(r"\mathbb{\placeholder{}}")
.preview(r"\mathbb{ABC}")
.id("legacy-Bbb")];

/// `frak`
pub const LEGACY_FRAK: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "哥特体简称",
    "Fraktur alias",
    &["frak", "简称", "哥特体", "字体"],
)
.template(r"\mathfrak{\placeholder{}}")
.preview(r"\mathfrak{ABC}")
.id("legacy-frak")];

/// `bold`
pub const LEGACY_BOLD: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "数学粗体简称",
    "Bold math alias",
    &["简称", "粗斜体", "字体"],
)
.template(r"\bm{\placeholder{}}")
.preview(r"\bm{A\alpha}")
.id("legacy-bold")];

/// `boldmath`
pub const LEGACY_BOLDMATH: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "粗数学声明",
    "Bold math declaration",
    &["boldmath", "粗斜体", "数学版本", "字体"],
)
.template(r"\bm{\placeholder{}}")
.preview(r"\bm{A\alpha}")
.id("legacy-boldmath")];

/// `pmb`
pub const POOR_MANS_BOLD: &[Editor] = &[row(
    Tab::Matrix,
    72,
    "模拟数学粗体",
    "Poor man's bold",
    &["pmb", "粗斜体", "粗体", "字体"],
)
.template(r"\bm{\placeholder{}}")
.preview(r"\bm{A\alpha}")
.id("poor-mans-bold")];

/// `norm`
pub const SHORTCUT_NORM: &[Editor] = &[row(
    Tab::Matrix,
    86,
    "范数简称",
    "Norm shorthand",
    &["norm", "physics", "简称", "范数"],
)
.template(r"\norm{\placeholder{}}")
.preview(r"\norm{\mathbf{x}}")
.id("shortcut-norm")];

/// `matrix`
pub const MATRIXPLAIN2: &[Editor] = &[row(
    Tab::Matrix,
    82,
    "无括号矩阵",
    "Plain matrix",
    &["matrix", "无括号矩阵"],
)
.command(r"\begin{matrix}")
.template(
    r"\begin{matrix}\placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{}\end{matrix}",
)
.preview(r"\begin{matrix}a&b\\c&d\end{matrix}")
.id("matrixplain2")];

/// `Bmatrix`
pub const BMATRIX2: &[Editor] = &[row(Tab::Matrix, 80, "花括号矩阵", "Brace matrix", &["Bmatrix", "花括号矩阵"]).command(r"\begin{Bmatrix}").template(r"\begin{Bmatrix}\placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{}\end{Bmatrix}").preview(r"\begin{Bmatrix}a&b\\c&d\end{Bmatrix}").id("Bmatrix2")];

/// `Vmatrix`
pub const VMATRIX2: &[Editor] = &[row(Tab::Matrix, 78, "双竖线矩阵", "Double-bar matrix", &["Vmatrix", "范数矩阵"]).command(r"\begin{Vmatrix}").template(r"\begin{Vmatrix}\placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{}\end{Vmatrix}").preview(r"\begin{Vmatrix}a&b\\c&d\end{Vmatrix}").id("Vmatrix2")];

/// `det`
pub const DET: &[Editor] = &[row(
    Tab::Matrix,
    82,
    "行列式算子",
    "Determinant operator",
    &["det", "行列式算子"],
)
.template(r"\det\left(\placeholder{}\right)")
.preview(r"\det(A)")];

/// `operatorname`
pub const TRACE: &[Editor] = &[
    row(Tab::Matrix, 78, "迹", "Trace", &["trace", "tr", "矩阵的迹"])
        .command(r"\operatorname{tr}")
        .template(r"\operatorname{tr}\left(\placeholder{}\right)")
        .preview(r"\operatorname{tr}(A)")
        .id("trace"),
    row(Tab::Matrix, 78, "秩", "Rank", &["rank", "矩阵的秩"])
        .command(r"\operatorname{rank}")
        .template(r"\operatorname{rank}\left(\placeholder{}\right)")
        .preview(r"\operatorname{rank}(A)")
        .id("rank"),
];

/// `lVert`
pub const NORM: &[Editor] = &[
    row(Tab::Matrix, 81, "范数", "Norm", &["norm", "范数"])
        .template(r"\left\lVert\placeholder{}\right\rVert")
        .preview(r"\lVert\mathbf{x}\rVert")
        .id("norm"),
    row(
        Tab::Structure,
        80,
        "左双竖线",
        "Left double vertical bar",
        &["left double bar", "左双竖线"],
    )
    .id("left-vert-double"),
];

/// `cdot`
pub const DOTPRODUCT: &[Editor] = &[row(
    Tab::Matrix,
    83,
    "点积",
    "Dot product",
    &["dot product", "点积", "内积"],
)
.id("dotproduct")];

/// `array`
pub const AUGMENTED_MATRIX: &[Editor] = &[row(Tab::Matrix, 74, "增广矩阵", "Augmented matrix", &["增广矩阵", "Augmented matrix"]).command(r"\begin{array}").template(r"\left[\begin{array}{cc|c}\placeholder{}&\placeholder{}&\placeholder{}\\\placeholder{}&\placeholder{}&\placeholder{}\end{array}\right]").id("augmented-matrix").variant()];
