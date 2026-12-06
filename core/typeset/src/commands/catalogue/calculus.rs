//! The catalogue rows of the entries first shown in the toolbar's tab of calculus.

use crate::commands::{row, Editor, Tab};

/// `int`
pub const INT: &[Editor] = &[
    row(
        Tab::Calculus,
        100,
        "定积分",
        "Integral",
        &["integral", "积分", "定积分"],
    )
    .template(r"\int_{\placeholder{}}^{\placeholder{}} \placeholder{}\,\mathrm{d}\placeholder{}")
    .preview(r"\int_a^b f(x)\,\mathrm{d}x"),
    row(
        Tab::Calculus,
        100,
        "裸积分符号",
        "Bare integral",
        &["bare integral", "integral symbol", "裸积分", "积分符号"],
    )
    .id("int-bare"),
    row(
        Tab::Calculus,
        99,
        "不定积分（无微分元）",
        "Indefinite integral without differential",
        &["integral no differential", "积分", "无微分元"],
    )
    .template(r"\int \placeholder{}")
    .preview(r"\int f(x)")
    .id("intplain-no-d"),
    row(
        Tab::Calculus,
        98,
        "定积分（无微分元）",
        "Bounded integral without differential",
        &["bounded integral no differential", "定积分", "无微分元"],
    )
    .template(r"\int_{\placeholder{}}^{\placeholder{}} \placeholder{}")
    .preview(r"\int_a^b f(x)")
    .id("int-bounds-no-d"),
    row(
        Tab::Calculus,
        99,
        "不定积分",
        "Indefinite integral",
        &["indefinite integral", "integral", "不定积分", "积分"],
    )
    .template(r"\int \placeholder{}\,\mathrm{d}\placeholder{}")
    .preview(r"\int f(x)\,\mathrm{d}x")
    .id("intplain"),
    row(
        Tab::Calculus,
        96,
        "曲线积分",
        "Line integral",
        &["line integral", "path integral", "曲线积分", "线积分"],
    )
    .template(r"\int_{\placeholder{}} \placeholder{}\,\mathrm{d}s")
    .preview(r"\int_C f\,\mathrm{d}s")
    .id("lineintegral"),
];

/// `iint`
pub const IINT: &[Editor] = &[
    row(
        Tab::Calculus,
        78,
        "二重积分",
        "Double integral",
        &["double integral", "二重积分"],
    )
    .template(r"\iint_{\placeholder{}} \placeholder{}\,\mathrm{d}A")
    .preview(r"\iint_D f\,\mathrm{d}A"),
    row(
        Tab::Calculus,
        96,
        "裸二重积分符号",
        "Bare double integral",
        &["bare double integral", "裸二重积分", "积分符号"],
    )
    .id("iint-bare"),
    row(
        Tab::Calculus,
        95,
        "二重积分（无微分元）",
        "Double integral without differential",
        &["double integral no differential", "二重积分", "无微分元"],
    )
    .template(r"\iint_{\placeholder{}} \placeholder{}")
    .preview(r"\iint_D f")
    .id("iint-no-d"),
    row(
        Tab::Calculus,
        94,
        "带上下限二重积分（无微分元）",
        "Bounded double integral without differential",
        &[
            "bounded double integral no differential",
            "二重积分",
            "上下限",
            "无微分元",
        ],
    )
    .template(r"\iint_{\placeholder{}}^{\placeholder{}} \placeholder{}")
    .preview(r"\iint_D^S f")
    .id("iint-bounds-no-d"),
    row(
        Tab::Calculus,
        91,
        "带上下限二重积分",
        "Bounded double integral",
        &["bounded double integral", "二重积分", "上下限"],
    )
    .template(r"\iint_{\placeholder{}}^{\placeholder{}} \placeholder{}\,\mathrm{d}A")
    .preview(r"\iint_D^S f\,\mathrm{d}A")
    .id("iint-bounds"),
    row(
        Tab::Calculus,
        95,
        "曲面积分",
        "Surface integral",
        &[
            "surface integral",
            "double integral",
            "曲面积分",
            "面积分",
            "二重积分",
        ],
    )
    .template(r"\iint_{\placeholder{}} \placeholder{}\,\mathrm{d}S")
    .preview(r"\iint_S f\,\mathrm{d}S")
    .id("surfaceintegral"),
];

/// `oint`
pub const OINT: &[Editor] = &[
    row(
        Tab::Calculus,
        76,
        "环路积分",
        "Contour integral",
        &["contour integral", "闭合积分", "环积分"],
    )
    .template(r"\oint_{\placeholder{}} \placeholder{}\,\mathrm{d}\placeholder{}")
    .preview(r"\oint_C \mathbf{F}\cdot\mathrm{d}\mathbf{r}"),
    row(
        Tab::Calculus,
        94,
        "裸环路积分符号",
        "Bare contour integral",
        &["bare contour integral", "裸环路积分", "积分符号"],
    )
    .id("oint-bare"),
    row(
        Tab::Calculus,
        91,
        "环路积分（无微分元）",
        "Contour integral without differential",
        &["contour integral no differential", "环路积分", "无微分元"],
    )
    .template(r"\oint_{\placeholder{}} \placeholder{}")
    .preview(r"\oint_C f")
    .id("oint-no-d"),
    row(
        Tab::Calculus,
        90,
        "带上下限环路积分（无微分元）",
        "Bounded contour integral without differential",
        &[
            "bounded contour integral no differential",
            "环路积分",
            "上下限",
            "无微分元",
        ],
    )
    .template(r"\oint_{\placeholder{}}^{\placeholder{}} \placeholder{}")
    .preview(r"\oint_C^D f")
    .id("oint-bounds-no-d"),
    row(
        Tab::Calculus,
        89,
        "带上下限环路积分",
        "Bounded contour integral",
        &["bounded contour integral", "环路积分", "上下限"],
    )
    .template(r"\oint_{\placeholder{}}^{\placeholder{}} \placeholder{}\,\mathrm{d}\placeholder{}")
    .preview(r"\oint_C^D f\,\mathrm{d}s")
    .id("oint-bounds"),
];

/// `sum`
pub const SUM: &[Editor] = &[
    row(
        Tab::Calculus,
        96,
        "求和",
        "Summation",
        &["summation", "求和", "西格玛"],
    )
    .template(r"\sum_{\placeholder{}}^{\placeholder{}} \placeholder{}")
    .preview(r"\sum_{i=1}^{n} a_i"),
    row(
        Tab::Calculus,
        98,
        "有限求和",
        "Finite sum",
        &["finite sum", "有限求和", "上下限"],
    )
    .template(r"\sum_{\placeholder{}=\placeholder{}}^{\placeholder{}} \placeholder{}")
    .preview(r"\sum_{k=1}^{n}a_k")
    .id("sum-finite"),
    row(
        Tab::Calculus,
        97,
        "无穷级数",
        "Infinite series",
        &["series", "summation", "级数", "无穷求和"],
    )
    .template(r"\sum_{\placeholder{}=0}^{\infty} \placeholder{}")
    .preview(r"\sum_{n=0}^{\infty}a_n")
    .id("series"),
    row(
        Tab::Calculus,
        95,
        "只有下限的求和",
        "Sum with lower limit",
        &[
            "sum lower limit",
            "summation subscript",
            "求和",
            "下限",
            "下标",
        ],
    )
    .template(r"\sum_{\placeholder{}} \placeholder{}")
    .preview(r"\sum_{i}a_i")
    .id("sum-lower"),
    row(
        Tab::Calculus,
        94,
        "只有上限的求和",
        "Sum with upper limit",
        &[
            "sum upper limit",
            "summation superscript",
            "求和",
            "上限",
            "上标",
        ],
    )
    .template(r"\sum^{\placeholder{}} \placeholder{}")
    .preview(r"\sum^{n}a_i")
    .id("sum-upper"),
];

/// `prod`
pub const PROD: &[Editor] = &[
    row(
        Tab::Calculus,
        79,
        "连乘",
        "Product",
        &["product", "乘积", "连乘"],
    )
    .template(r"\prod_{\placeholder{}}^{\placeholder{}} \placeholder{}")
    .preview(r"\prod_{i=1}^{n} a_i"),
    row(
        Tab::Calculus,
        92,
        "有限连乘",
        "Finite product",
        &["finite product", "有限连乘", "上下限"],
    )
    .template(r"\prod_{\placeholder{}=\placeholder{}}^{\placeholder{}} \placeholder{}")
    .preview(r"\prod_{k=1}^{n}a_k")
    .id("prod-finite"),
    row(
        Tab::Calculus,
        94,
        "无穷乘积",
        "Infinite product",
        &["infinite product", "product", "无穷乘积", "连乘"],
    )
    .template(r"\prod_{\placeholder{}=1}^{\infty} \placeholder{}")
    .preview(r"\prod_{n=1}^{\infty}a_n")
    .id("productseries"),
    row(
        Tab::Calculus,
        91,
        "只有下限的连乘",
        "Product with lower limit",
        &["product lower limit", "连乘", "下限", "下标"],
    )
    .template(r"\prod_{\placeholder{}} \placeholder{}")
    .preview(r"\prod_{i}a_i")
    .id("prod-lower"),
    row(
        Tab::Calculus,
        90,
        "只有上限的连乘",
        "Product with upper limit",
        &["product upper limit", "连乘", "上限", "上标"],
    )
    .template(r"\prod^{\placeholder{}} \placeholder{}")
    .preview(r"\prod^{n}a_i")
    .id("prod-upper"),
];

/// `lim`
pub const LIM: &[Editor] = &[
    row(Tab::Calculus, 92, "极限", "Limit", &["limit", "极限"])
        .template(r"\lim_{\placeholder{}\to\placeholder{}} \placeholder{}")
        .preview(r"\lim_{x\to 0} f(x)"),
    row(
        Tab::Calculus,
        95,
        "无穷远极限",
        "Limit at infinity",
        &["limit infinity", "无穷远极限"],
    )
    .template(r"\lim_{\placeholder{}\to\infty} \placeholder{}")
    .preview(r"\lim_{x\to\infty}f(x)")
    .id("lim-infty"),
    row(
        Tab::Calculus,
        93,
        "左极限",
        "Left-hand limit",
        &["left limit", "左极限"],
    )
    .template(r"\lim_{\placeholder{}\to\placeholder{}^{-}} \placeholder{}")
    .preview(r"\lim_{x\to a^-}f(x)")
    .id("lim-left"),
    row(
        Tab::Calculus,
        93,
        "右极限",
        "Right-hand limit",
        &["right limit", "右极限"],
    )
    .template(r"\lim_{\placeholder{}\to\placeholder{}^{+}} \placeholder{}")
    .preview(r"\lim_{x\to a^+}f(x)")
    .id("lim-right"),
];

/// `partial`
pub const PARTIAL: &[Editor] = &[
    row(
        Tab::Calculus,
        86,
        "偏导符号",
        "Partial derivative symbol",
        &["partial", "偏导", "偏微分", "偏导符号"],
    ),
    row(
        Tab::Calculus,
        82,
        "二阶偏导",
        "Second partial",
        &["second partial", "二阶偏导"],
    )
    .command(r"\partial^2")
    .template(r"\frac{\partial^{2}\placeholder{}}{\partial\placeholder{}^{2}}")
    .preview(r"\frac{\partial^{2}f}{\partial x^{2}}")
    .id("partialsecond"),
    row(
        Tab::Calculus,
        81,
        "混合偏导",
        "Mixed partial",
        &["mixed partial", "混合偏导"],
    )
    .command(r"\partial^2")
    .template(r"\frac{\partial^{2}\placeholder{}}{\partial\placeholder{}\partial\placeholder{}}")
    .preview(r"\frac{\partial^{2}f}{\partial x\partial y}")
    .id("mixedpartial"),
    row(Tab::Physics, 81, "四维偏导", "Four-gradient", &[])
        .command(r"\partial_{\mu}")
        .id("four-gradient"),
];

/// `nabla`
pub const NABLA: &[Editor] = &[
    row(
        Tab::Calculus,
        74,
        "Nabla 算子",
        "Nabla",
        &["gradient", "del", "梯度", "哈密顿算子"],
    )
    .preview(r"\nabla f"),
    row(Tab::Physics, 88, "拉普拉斯算子", "Laplacian", &[])
        .command(r"\nabla^{2}")
        .id("laplacian"),
    row(Tab::Physics, 86, "散度", "Divergence", &[])
        .command(r"\nabla\cdot")
        .id("divergence"),
    row(Tab::Physics, 86, "旋度", "Curl", &[])
        .command(r"\nabla\times")
        .id("curl"),
];

/// `infty`
pub const INFTY: &[Editor] = &[row(
    Tab::Calculus,
    88,
    "无穷",
    "Infinity",
    &["infinity", "无穷大"],
)];

/// `dd`
pub const SHORTCUT_DD: &[Editor] = &[row(
    Tab::Calculus,
    88,
    "微分元简称",
    "Differential shorthand",
    &["dd", "physics", "简称", "微分"],
)
.template(r"\dd{\placeholder{}}")
.preview(r"\dd{x}")
.id("shortcut-dd")];

/// `dv`
pub const SHORTCUT_DV: &[Editor] = &[row(
    Tab::Calculus,
    88,
    "导数简称",
    "Derivative shorthand",
    &["dv", "physics", "导数"],
)
.template(r"\dv{\placeholder{}}{\placeholder{}}")
.preview(r"\dv{f}{x}")
.id("shortcut-dv")];

/// `pdv`
pub const SHORTCUT_PDV: &[Editor] = &[row(
    Tab::Calculus,
    88,
    "偏导简称",
    "Partial derivative shorthand",
    &["pdv", "physics", "偏导"],
)
.template(r"\pdv{\placeholder{}}{\placeholder{}}")
.preview(r"\pdv{f}{x}")
.id("shortcut-pdv")];

/// `iiint`
pub const IIINT_BARE: &[Editor] = &[
    row(
        Tab::Calculus,
        95,
        "裸三重积分符号",
        "Bare triple integral",
        &["bare triple integral", "裸三重积分", "积分符号"],
    )
    .id("iiint-bare"),
    row(
        Tab::Calculus,
        93,
        "三重积分（无微分元）",
        "Triple integral without differential",
        &["triple integral no differential", "三重积分", "无微分元"],
    )
    .template(r"\iiint_{\placeholder{}} \placeholder{}")
    .preview(r"\iiint_V f")
    .id("iiint-no-d"),
    row(
        Tab::Calculus,
        92,
        "带上下限三重积分（无微分元）",
        "Bounded triple integral without differential",
        &[
            "bounded triple integral no differential",
            "三重积分",
            "上下限",
            "无微分元",
        ],
    )
    .template(r"\iiint_{\placeholder{}}^{\placeholder{}} \placeholder{}")
    .preview(r"\iiint_V^W f")
    .id("iiint-bounds-no-d"),
    row(
        Tab::Calculus,
        90,
        "带上下限三重积分",
        "Bounded triple integral",
        &["bounded triple integral", "三重积分", "上下限"],
    )
    .template(r"\iiint_{\placeholder{}}^{\placeholder{}} \placeholder{}\,\mathrm{d}V")
    .preview(r"\iiint_V^W f\,\mathrm{d}V")
    .id("iiint-bounds"),
    row(
        Tab::Calculus,
        94,
        "三重积分",
        "Triple integral",
        &["triple integral", "三重积分"],
    )
    .template(r"\iiint_{\placeholder{}} \placeholder{}\,\mathrm{d}V")
    .preview(r"\iiint_V f\,\mathrm{d}V"),
    row(
        Tab::Calculus,
        93,
        "体积分",
        "Volume integral",
        &["volume integral", "体积分"],
    )
    .template(r"\iiint_{\placeholder{}} \placeholder{}\,\mathrm{d}V")
    .preview(r"\iiint_V f\,\mathrm{d}V")
    .id("volumeintegral"),
];

/// `oiint`
pub const OIINT_BARE: &[Editor] = &[
    row(
        Tab::Calculus,
        93,
        "裸闭合二重积分",
        "Bare closed double integral",
        &[
            "bare closed surface integral",
            "oiint",
            "裸闭合曲面积分",
            "积分符号",
        ],
    )
    .id("oiint-bare"),
    row(
        Tab::Calculus,
        89,
        "闭合曲面积分（无微分元）",
        "Closed surface integral without differential",
        &[
            "closed surface integral no differential",
            "闭合曲面积分",
            "无微分元",
        ],
    )
    .template(r"\oiint_{\placeholder{}} \placeholder{}")
    .preview(r"\oiint_S f")
    .id("oiint-no-d"),
    row(
        Tab::Calculus,
        92,
        "闭合曲面积分",
        "Closed surface integral",
        &[
            "closed surface integral",
            "oiint",
            "闭合曲面积分",
            "闭合面积分",
        ],
    )
    .template(r"\oiint_{\placeholder{}} \placeholder{}\,\mathrm{d}S")
    .preview(r"\oiint_S \mathbf{F}\cdot\mathrm{d}\mathbf{S}")
    .id("closed-surface-integral"),
    row(
        Tab::Calculus,
        82,
        "闭合二重积分",
        "Closed double integral",
        &["闭合二重积分", "Closed double integral"],
    )
    .template(r"\oiint_{\placeholder{}}^{\placeholder{}} \placeholder{}")
    .variant(),
];

/// `oiiint`
pub const OIIINT_BARE: &[Editor] = &[
    row(
        Tab::Calculus,
        92,
        "裸闭合三重积分",
        "Bare closed triple integral",
        &[
            "bare closed volume integral",
            "oiiint",
            "裸闭合体积分",
            "积分符号",
        ],
    )
    .id("oiiint-bare"),
    row(
        Tab::Calculus,
        88,
        "闭合体积分（无微分元）",
        "Closed volume integral without differential",
        &[
            "closed volume integral no differential",
            "闭合体积分",
            "无微分元",
        ],
    )
    .template(r"\oiiint_{\placeholder{}} \placeholder{}")
    .preview(r"\oiiint_V f")
    .id("oiiint-no-d"),
    row(
        Tab::Calculus,
        87,
        "闭合体积分",
        "Closed volume integral",
        &["closed volume integral", "oiiint", "闭合体积分"],
    )
    .template(r"\oiiint_{\placeholder{}} \placeholder{}\,\mathrm{d}V")
    .preview(r"\oiiint_V f\,\mathrm{d}V")
    .id("closed-volume-integral"),
    row(
        Tab::Calculus,
        81,
        "闭合三重积分",
        "Closed triple integral",
        &["闭合三重积分", "Closed triple integral"],
    )
    .template(r"\oiiint_{\placeholder{}}^{\placeholder{}} \placeholder{}")
    .variant(),
];

/// `.`
pub const EVALBAR: &[Editor] = &[row(
    Tab::Calculus,
    80,
    "代入上下限",
    "Evaluation",
    &["evaluate", "代入", "上下限"],
)
.command(r"\left.")
.template(r"\left.\placeholder{}\right|_{\placeholder{}}^{\placeholder{}}")
.preview(r"\left.F(x)\right|_a^b")
.id("evalbar")];

/// `coprod`
pub const COPRODUCT: &[Editor] = &[row(
    Tab::Calculus,
    84,
    "余积",
    "Coproduct",
    &["coproduct", "余积"],
)
.template(r"\coprod_{\placeholder{}}^{\placeholder{}} \placeholder{}")
.preview(r"\coprod_{i=1}^{n} A_i")
.id("coproduct")];

/// `log`
pub const LOG: &[Editor] = &[row(
    Tab::Calculus,
    86,
    "对数",
    "Logarithm",
    &["logarithm", "对数"],
)
.template(r"\log_{\placeholder{}}\left(\placeholder{}\right)")
.preview(r"\log_a x")];

/// `ln`
pub const LN: &[Editor] = &[row(
    Tab::Calculus,
    87,
    "自然对数",
    "Natural log",
    &["natural log", "自然对数"],
)
.template(r"\ln\left(\placeholder{}\right)")
.preview(r"\ln x")];

/// `exp`
pub const EXP: &[Editor] = &[row(
    Tab::Calculus,
    85,
    "指数函数",
    "Exponential",
    &["exponential", "指数函数"],
)
.template(r"\exp\left(\placeholder{}\right)")
.preview(r"\exp(x)")];

/// `sin`
pub const SIN: &[Editor] = &[row(Tab::Calculus, 89, "正弦", "Sine", &["sine", "正弦"])
    .template(r"\sin\left(\placeholder{}\right)")
    .preview(r"\sin x")];

/// `cos`
pub const COS: &[Editor] = &[
    row(Tab::Calculus, 89, "余弦", "Cosine", &["cosine", "余弦"])
        .template(r"\cos\left(\placeholder{}\right)")
        .preview(r"\cos x"),
];

/// `tan`
pub const TAN: &[Editor] = &[
    row(Tab::Calculus, 84, "正切", "Tangent", &["tangent", "正切"])
        .template(r"\tan\left(\placeholder{}\right)")
        .preview(r"\tan x"),
];

/// `arcsin`
pub const ARCSIN: &[Editor] = &[row(
    Tab::Calculus,
    74,
    "反正弦",
    "Arcsine",
    &["arcsine", "反正弦"],
)
.template(r"\arcsin\left(\placeholder{}\right)")
.preview(r"\arcsin x")];

/// `arccos`
pub const ARCCOS: &[Editor] = &[row(
    Tab::Calculus,
    74,
    "反余弦",
    "Arccosine",
    &["arccosine", "反余弦"],
)
.template(r"\arccos\left(\placeholder{}\right)")
.preview(r"\arccos x")];

/// `arctan`
pub const ARCTAN: &[Editor] = &[row(
    Tab::Calculus,
    74,
    "反正切",
    "Arctangent",
    &["arctangent", "反正切"],
)
.template(r"\arctan\left(\placeholder{}\right)")
.preview(r"\arctan x")];

/// `min`
pub const MIN: &[Editor] = &[row(
    Tab::Calculus,
    78,
    "最小值",
    "Minimum",
    &["minimum", "最小值"],
)
.template(r"\min_{\placeholder{}}\placeholder{}")
.preview(r"\min_x f(x)")];

/// `max`
pub const MAX: &[Editor] = &[row(
    Tab::Calculus,
    78,
    "最大值",
    "Maximum",
    &["maximum", "最大值"],
)
.template(r"\max_{\placeholder{}}\placeholder{}")
.preview(r"\max_x f(x)")];

/// `fint`
pub const FINT: &[Editor] = &[row(
    Tab::Calculus,
    84,
    "平均积分",
    "Average integral",
    &["平均积分", "Average integral"],
)
.template(r"\fint_{\placeholder{}}^{\placeholder{}} \placeholder{}")
.variant()];

/// `intbar`
pub const DASHINT: &[Editor] = &[row(
    Tab::Calculus,
    83,
    "单划线平均积分",
    "Dashed integral",
    &["单划线平均积分", "Dashed integral"],
)
.command(r"\dashint")
.template(r"\intbar_{\placeholder{}}^{\placeholder{}} \placeholder{}")
.variant()];

/// `intBar`
pub const DDASHINT: &[Editor] = &[row(
    Tab::Calculus,
    82,
    "双划线平均积分",
    "Double-dashed integral",
    &["双划线平均积分", "Double-dashed integral"],
)
.command(r"\ddashint")
.template(r"\intBar_{\placeholder{}}^{\placeholder{}} \placeholder{}")
.variant()];

/// `ointctrclockwise`
pub const OINTCTRCLOCKWISE: &[Editor] = &[row(
    Tab::Calculus,
    80,
    "逆时针闭合积分",
    "Counterclockwise contour integral",
    &["逆时针闭合积分", "Counterclockwise contour integral"],
)
.template(r"\ointctrclockwise_{\placeholder{}}^{\placeholder{}} \placeholder{}")
.variant()];

/// `varointclockwise`
pub const VAROINTCLOCKWISE: &[Editor] = &[row(
    Tab::Calculus,
    79,
    "顺时针环路积分",
    "Clockwise contour integral",
    &["顺时针环路积分", "Clockwise contour integral"],
)
.template(r"\varointclockwise_{\placeholder{}}^{\placeholder{}} \placeholder{}")
.variant()];

/// `varointctrclockwise`
pub const VAROINTCTRCLOCKWISE: &[Editor] = &[row(
    Tab::Calculus,
    79,
    "逆时针环路积分",
    "Counterclockwise variant contour integral",
    &[
        "逆时针环路积分",
        "Counterclockwise variant contour integral",
    ],
)
.template(r"\varointctrclockwise_{\placeholder{}}^{\placeholder{}} \placeholder{}")
.variant()];

/// `bigcap`
pub const BIGCAP_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的大交",
    "Big intersection with limits",
    &["带上下限的大交", "Big intersection with limits"],
)
.template(r"\bigcap_{i=1}^{n} \placeholder{}")
.id("bigcap-limits")
.variant()];

/// `bigcup`
pub const BIGCUP_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的大并",
    "Big union with limits",
    &["带上下限的大并", "Big union with limits"],
)
.template(r"\bigcup_{i=1}^{n} \placeholder{}")
.id("bigcup-limits")
.variant()];

/// `bigsqcup`
pub const BIGSQCUP_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的不交并",
    "Disjoint union with limits",
    &["带上下限的不交并", "Disjoint union with limits"],
)
.template(r"\bigsqcup_{i=1}^{n} \placeholder{}")
.id("bigsqcup-limits")
.variant()];

/// `bigvee`
pub const BIGVEE_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的大析取",
    "Big logical OR with limits",
    &["带上下限的大析取", "Big logical OR with limits"],
)
.template(r"\bigvee_{i=1}^{n} \placeholder{}")
.id("bigvee-limits")
.variant()];

/// `bigwedge`
pub const BIGWEDGE_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的大合取",
    "Big logical AND with limits",
    &["带上下限的大合取", "Big logical AND with limits"],
)
.template(r"\bigwedge_{i=1}^{n} \placeholder{}")
.id("bigwedge-limits")
.variant()];

/// `bigodot`
pub const BIGODOT_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的大点积",
    "Big odot with limits",
    &["带上下限的大点积", "Big odot with limits"],
)
.template(r"\bigodot_{i=1}^{n} \placeholder{}")
.id("bigodot-limits")
.variant()];

/// `bigoplus`
pub const BIGOPLUS_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的直和",
    "Direct sum with limits",
    &["带上下限的直和", "Direct sum with limits"],
)
.template(r"\bigoplus_{i=1}^{n} \placeholder{}")
.id("bigoplus-limits")
.variant()];

/// `bigotimes`
pub const BIGOTIMES_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的张量积",
    "Tensor product with limits",
    &["带上下限的张量积", "Tensor product with limits"],
)
.template(r"\bigotimes_{i=1}^{n} \placeholder{}")
.id("bigotimes-limits")
.variant()];

/// `biguplus`
pub const BIGUPLUS_LIMITS: &[Editor] = &[row(
    Tab::Calculus,
    70,
    "带上下限的多重并",
    "Multiset union with limits",
    &["带上下限的多重并", "Multiset union with limits"],
)
.template(r"\biguplus_{i=1}^{n} \placeholder{}")
.id("biguplus-limits")
.variant()];
