//! The catalogue rows of the entries first shown in the toolbar's tab of structures.

use crate::commands::{row, Editor, Tab};

/// `dddot`
pub const DDDOT_ACCENT: &[Editor] = &[row(
    Tab::Structure,
    77,
    "三点重音",
    "Triple dot accent",
    &["triple dot", "三点", "重音"],
)
.template(r"\dddot{\placeholder{}}")
.preview(r"\dddot{x}")
.id("dddot-accent")];

/// `ddddot`
pub const DDDDOT_ACCENT: &[Editor] = &[row(
    Tab::Structure,
    76,
    "四点重音",
    "Quadruple dot accent",
    &["quadruple dot", "四点", "重音"],
)
.template(r"\ddddot{\placeholder{}}")
.preview(r"\ddddot{x}")
.id("ddddot-accent")];

/// `bar`
pub const BAR_ACCENT: &[Editor] = &[row(
    Tab::Structure,
    75,
    "短横重音",
    "Bar accent",
    &["bar accent", "横线", "重音"],
)
.template(r"\bar{\placeholder{}}")
.preview(r"\bar{x}")
.id("bar-accent")];

/// `frac`
pub const FRAC: &[Editor] = &[
    row(
        Tab::Structure,
        100,
        "分式",
        "Fraction",
        &["divide", "fraction", "分数", "除法"],
    )
    .template(r"\frac{\placeholder{}}{\placeholder{}}")
    .preview(r"\frac{a}{b}"),
    row(
        Tab::Calculus,
        91,
        "导数",
        "Derivative",
        &["derivative", "导数", "微分"],
    )
    .command(r"\frac{d}{dx}")
    .template(r"\frac{\mathrm{d}\placeholder{}}{\mathrm{d}\placeholder{}}")
    .preview(r"\frac{\mathrm{d}f}{\mathrm{d}x}")
    .id("derivative"),
    row(
        Tab::Calculus,
        90,
        "偏导数",
        "Partial derivative",
        &["partial derivative", "偏导数", "偏导"],
    )
    .command(r"\frac{\partial}{\partial x}")
    .template(r"\frac{\partial\placeholder{}}{\partial\placeholder{}}")
    .preview(r"\frac{\partial f}{\partial x}")
    .id("partialderivative-frac"),
    row(
        Tab::Calculus,
        83,
        "二阶导数",
        "Second derivative",
        &["second derivative", "二阶导数"],
    )
    .command(r"\frac{d^2}{dx^2}")
    .template(r"\frac{\mathrm{d}^{2}\placeholder{}}{\mathrm{d}\placeholder{}^{2}}")
    .preview(r"\frac{\mathrm{d}^{2}f}{\mathrm{d}x^{2}}")
    .id("secondderivative"),
];

/// `sqrt`
pub const SQRT: &[Editor] = &[
    row(
        Tab::Structure,
        98,
        "平方根",
        "Square root",
        &["root", "square root", "根号", "开方"],
    )
    .template(r"\sqrt{\placeholder{}}")
    .preview(r"\sqrt{x}"),
    row(
        Tab::Structure,
        82,
        "n 次根",
        "Nth root",
        &["nth root", "根式"],
    )
    .template(r"\sqrt[\placeholder{}]{\placeholder{}}")
    .preview(r"\sqrt[n]{x}")
    .id("nthroot"),
];

/// `(`
pub const PARENTHESES: &[Editor] = &[row(
    Tab::Structure,
    84,
    "自适应圆括号",
    "Parentheses",
    &["bracket", "parentheses", "括号", "圆括号"],
)
.command(r"\left")
.template(r"\left(\placeholder{}\right)")
.preview(r"\left(x\right)")
.id("parentheses")];

/// `|`
pub const ABSOLUTE: &[Editor] = &[
    row(
        Tab::Structure,
        83,
        "绝对值",
        "Absolute value",
        &["abs", "absolute", "模", "绝对值"],
    )
    .command(r"\left|")
    .template(r"\left|\placeholder{}\right|")
    .preview(r"\left|x\right|")
    .id("absolute"),
    row(
        Tab::Physics,
        91,
        "外积",
        "Outer product",
        &["outer product", "ket bra", "外积", "狄拉克"],
    )
    .command(r"|\psi\rangle\langle\phi|")
    .template(r"\ketbra{\placeholder{}}{\placeholder{}}")
    .preview(r"\ketbra{\psi}{\phi}")
    .id("outerproduct"),
];

/// `binom`
pub const BINOM: &[Editor] = &[row(
    Tab::Structure,
    72,
    "二项式",
    "Binomial",
    &["choose", "binomial", "组合数"],
)
.template(r"\binom{\placeholder{}}{\placeholder{}}")
.preview(r"\binom{n}{k}")];

/// `overset`
pub const OVERSET: &[Editor] = &[row(
    Tab::Structure,
    70,
    "上方标注",
    "Overset",
    &["over set", "upper annotation", "上方标注", "上置符号"],
)
.template(r"\overset{\placeholder{}}{\placeholder{}}")
.preview(r"\overset{a}{b}")];

/// `underset`
pub const UNDERSET: &[Editor] = &[row(
    Tab::Structure,
    69,
    "下方标注",
    "Underset",
    &["under set", "lower annotation", "下方标注", "下置符号"],
)
.template(r"\underset{\placeholder{}}{\placeholder{}}")
.preview(r"\underset{a}{b}")];

/// `overunderset`
pub const OVERUNDERSET: &[Editor] = &[row(
    Tab::Structure,
    68,
    "上下标注",
    "Over-underset",
    &[
        "over under set",
        "upper lower annotation",
        "上下标注",
        "上下置符号",
    ],
)
.template(r"\overset{\placeholder{}}{\underset{\placeholder{}}{\placeholder{}}}")
.preview(r"\overset{a}{\underset{c}{b}}")];

/// `stackrel`
pub const STACKREL: &[Editor] = &[row(
    Tab::Structure,
    67,
    "叠加关系",
    "Stacked relation",
    &["stack relation", "叠加关系", "上方关系"],
)
.template(r"\stackrel{\placeholder{}}{\placeholder{}}")
.preview(r"\stackrel{a}{b}")];

/// `stackbin`
pub const STACKBIN: &[Editor] = &[row(
    Tab::Structure,
    66,
    "叠加二元符号",
    "Stacked binary",
    &["stack binary", "叠加符号", "二元符号"],
)
.template(r"\stackbin{\placeholder{}}{\placeholder{}}")
.preview(r"\stackbin{a}{b}")];

/// `overarc`
pub const OVERARC: &[Editor] = &[row(
    Tab::Structure,
    65,
    "上弧线",
    "Over arc",
    &["over arc", "上弧线", "圆弧"],
)
.template(r"\overarc{\placeholder{}}")
.preview(r"\overarc{AB}")];

/// `overline`
pub const OVERLINE: &[Editor] = &[row(
    Tab::Structure,
    65,
    "上划线",
    "Overline",
    &["over line", "上划线", "共轭"],
)
.template(r"\overline{\placeholder{}}")
.preview(r"\overline{AB}")];

/// `overbrace`
pub const OVERBRACE: &[Editor] = &[
    row(
        Tab::Structure,
        73,
        "上花括号",
        "Overbrace",
        &["over brace", "上花括号", "上括号"],
    )
    .template(r"\overbrace{\placeholder{}}")
    .preview(r"\overbrace{a+b}"),
    row(
        Tab::Structure,
        72,
        "上花括号注释",
        "Annotated overbrace",
        &["overbrace", "上括注"],
    )
    .template(r"\overbrace{\placeholder{}}^{\placeholder{}}")
    .preview(r"\overbrace{a+\cdots+a}^{n}")
    .id("overbrace-annotation"),
];

/// `overgroup`
pub const OVERGROUP: &[Editor] = &[row(
    Tab::Structure,
    63,
    "上分组弧",
    "Overgroup",
    &["over group", "上分组", "分组弧"],
)
.template(r"\overgroup{\placeholder{}}")
.preview(r"\overgroup{AB}")];

/// `overparen`
pub const OVERPAREN: &[Editor] = &[row(
    Tab::Structure,
    63,
    "上圆弧",
    "Overparen",
    &["over paren", "上圆弧", "上圆括号"],
)
.template(r"\overparen{\placeholder{}}")
.preview(r"\overparen{AB}")];

/// `overleftarrow`
pub const OVERLEFTARROW: &[Editor] = &[row(
    Tab::Structure,
    62,
    "上左箭头",
    "Over left arrow",
    &["over left arrow", "上方左箭头"],
)
.template(r"\overleftarrow{\placeholder{}}")
.preview(r"\overleftarrow{AB}")];

/// `overrightarrow`
pub const OVERRIGHTARROW: &[Editor] = &[row(
    Tab::Structure,
    62,
    "上右箭头",
    "Over right arrow",
    &["over right arrow", "上方右箭头", "向量"],
)
.template(r"\overrightarrow{\placeholder{}}")
.preview(r"\overrightarrow{AB}")];

/// `overleftrightarrow`
pub const OVERLEFTRIGHTARROW: &[Editor] = &[row(
    Tab::Structure,
    61,
    "上双向箭头",
    "Over left-right arrow",
    &["over left right arrow", "上方双向箭头"],
)
.template(r"\overleftrightarrow{\placeholder{}}")
.preview(r"\overleftrightarrow{AB}")];

/// `overleftharpoon`
pub const OVERLEFTHARPOON: &[Editor] = &[row(
    Tab::Structure,
    60,
    "上左鱼叉箭头",
    "Over left harpoon",
    &["over left harpoon", "上方左鱼叉箭头"],
)
.template(r"\overleftharpoon{\placeholder{}}")
.preview(r"\overleftharpoon{AB}")];

/// `overrightharpoon`
pub const OVERRIGHTHARPOON: &[Editor] = &[row(
    Tab::Structure,
    60,
    "上右鱼叉箭头",
    "Over right harpoon",
    &["over right harpoon", "上方右鱼叉箭头"],
)
.template(r"\overrightharpoon{\placeholder{}}")
.preview(r"\overrightharpoon{AB}")];

/// `overlinesegment`
pub const OVERLINESEGMENT: &[Editor] = &[row(
    Tab::Structure,
    59,
    "上线段",
    "Over line segment",
    &["over line segment", "上线段", "上方线段"],
)
.template(r"\overlinesegment{\placeholder{}}")
.preview(r"\overlinesegment{AB}")];

/// `underarc`
pub const UNDERARC: &[Editor] = &[row(
    Tab::Structure,
    65,
    "下弧线",
    "Under arc",
    &["under arc", "下弧线", "圆弧"],
)
.template(r"\underarc{\placeholder{}}")
.preview(r"\underarc{AB}")];

/// `underline`
pub const UNDERLINE: &[Editor] = &[row(
    Tab::Structure,
    65,
    "下划线",
    "Underline",
    &["under line", "下划线"],
)
.template(r"\underline{\placeholder{}}")
.preview(r"\underline{AB}")];

/// `underbrace`
pub const UNDERBRACE: &[Editor] = &[
    row(
        Tab::Structure,
        73,
        "下花括号",
        "Underbrace",
        &["under brace", "下花括号", "下括号"],
    )
    .template(r"\underbrace{\placeholder{}}")
    .preview(r"\underbrace{a+b}"),
    row(
        Tab::Structure,
        72,
        "下花括号注释",
        "Annotated underbrace",
        &["underbrace", "下括注"],
    )
    .template(r"\underbrace{\placeholder{}}_{\placeholder{}}")
    .preview(r"\underbrace{a+\cdots+a}_{n}")
    .id("underbrace-annotation"),
];

/// `undergroup`
pub const UNDERGROUP: &[Editor] = &[row(
    Tab::Structure,
    63,
    "下分组弧",
    "Undergroup",
    &["under group", "下分组", "分组弧"],
)
.template(r"\undergroup{\placeholder{}}")
.preview(r"\undergroup{AB}")];

/// `underparen`
pub const UNDERPAREN: &[Editor] = &[row(
    Tab::Structure,
    63,
    "下圆弧",
    "Underparen",
    &["under paren", "下圆弧", "下圆括号"],
)
.template(r"\underparen{\placeholder{}}")
.preview(r"\underparen{AB}")];

/// `underleftarrow`
pub const UNDERLEFTARROW: &[Editor] = &[row(
    Tab::Structure,
    62,
    "下左箭头",
    "Under left arrow",
    &["under left arrow", "下方左箭头"],
)
.template(r"\underleftarrow{\placeholder{}}")
.preview(r"\underleftarrow{AB}")];

/// `underrightarrow`
pub const UNDERRIGHTARROW: &[Editor] = &[row(
    Tab::Structure,
    62,
    "下右箭头",
    "Under right arrow",
    &["under right arrow", "下方右箭头"],
)
.template(r"\underrightarrow{\placeholder{}}")
.preview(r"\underrightarrow{AB}")];

/// `underleftrightarrow`
pub const UNDERLEFTRIGHTARROW: &[Editor] = &[row(
    Tab::Structure,
    61,
    "下双向箭头",
    "Under left-right arrow",
    &["under left right arrow", "下方双向箭头"],
)
.template(r"\underleftrightarrow{\placeholder{}}")
.preview(r"\underleftrightarrow{AB}")];

/// `underlinesegment`
pub const UNDERLINESEGMENT: &[Editor] = &[row(
    Tab::Structure,
    59,
    "下线段",
    "Under line segment",
    &["under line segment", "下线段", "下方线段"],
)
.template(r"\underlinesegment{\placeholder{}}")
.preview(r"\underlinesegment{AB}")];

/// `mathbin`
pub const CORE_MATHBIN: &[Editor] = &[row(
    Tab::Structure,
    64,
    "二元运算类分组",
    "Binary atom group",
    &["mathbin", "二元运算", "atom class", "binary"],
)
.template(r"\mathbin{\placeholder{}}")
.preview(r"a\mathbin{+}b")
.id("core-mathbin")];

/// `substack`
pub const CORE_SUBSTACK: &[Editor] = &[row(
    Tab::Structure,
    74,
    "多行下标",
    "Substack",
    &["substack", "amsmath", "多行", "下标"],
)
.template(r"\substack{\placeholder{}}")
.preview(r"\begin{array}{c}i<j\\i+j=n\end{array}")
.id("core-substack")];

/// `prescript`
pub const CORE_PRESCRIPT: &[Editor] = &[row(
    Tab::Structure,
    70,
    "左上下标",
    "Prescript",
    &["prescript", "mathtools", "左上标", "左下标"],
)
.template(r"\prescript{\placeholder{}}{\placeholder{}}{\placeholder{}}")
.preview(r"\prescript{14}{6}{C}")
.id("core-prescript")];

/// `sideset`
pub const CORE_SIDESET: &[Editor] = &[row(
    Tab::Structure,
    66,
    "算符左右标记",
    "Side-set operator",
    &["sideset", "amsmath", "算符", "上下标"],
)
.template(
    r"\sideset{_\placeholder{}^\placeholder{}}{_\placeholder{}^\placeholder{}}{\placeholder{}}",
)
.preview(r"\sideset{_a^b}{_c^d}{\sum}")
.id("core-sideset")];

/// `abs`
pub const SHORTCUT_ABS: &[Editor] = &[row(
    Tab::Structure,
    86,
    "绝对值简称",
    "Absolute value shorthand",
    &["abs", "physics", "简称", "绝对值"],
)
.template(r"\abs{\placeholder{}}")
.preview(r"\abs{x}")
.id("shortcut-abs")];

/// `/`
pub const LINEAR_FRACTION: &[Editor] = &[row(
    Tab::Structure,
    82,
    "线性分式",
    "Linear fraction",
    &["slash fraction", "linear fraction", "斜线分式", "线性分数"],
)
.template(r"\placeholder{}/\placeholder{}")
.preview("a/b")
.id("linear-fraction")];

/// `nicefrac`
pub const SKEWED_FRACTION: &[Editor] = &[row(
    Tab::Structure,
    81,
    "斜式分式",
    "Skewed fraction",
    &["nicefrac", "skewed fraction", "斜式分数", "斜线分式"],
)
.template(r"\nicefrac{\placeholder{}}{\placeholder{}}")
.preview(r"\nicefrac{a}{b}")
.id("skewed-fraction")];

/// `tfrac`
pub const SMALLFRAC: &[Editor] = &[row(
    Tab::Structure,
    79,
    "行内分式",
    "Text fraction",
    &["tfrac", "小分式"],
)
.template(r"\tfrac{\placeholder{}}{\placeholder{}}")
.preview(r"\tfrac{a}{b}")
.id("smallfrac")];

/// `dfrac`
pub const DISPLAYFRAC: &[Editor] = &[row(
    Tab::Structure,
    78,
    "大型分式",
    "Display fraction",
    &["dfrac", "大分式"],
)
.template(r"\dfrac{\placeholder{}}{\placeholder{}}")
.preview(r"\dfrac{a}{b}")
.id("displayfrac")];

/// `[`
pub const BRACKETS: &[Editor] = &[
    row(
        Tab::Structure,
        81,
        "方括号",
        "Brackets",
        &["square brackets", "方括号"],
    )
    .command(r"\left[")
    .template(r"\left[\placeholder{}\right]")
    .preview(r"\left[x\right]")
    .id("brackets"),
    row(
        Tab::Physics,
        88,
        "对易子",
        "Commutator",
        &["commutator", "对易子"],
    )
    .template(r"\left[\placeholder{},\placeholder{}\right]")
    .preview("[A,B]")
    .id("commutator"),
];

/// `{`
pub const BRACES: &[Editor] = &[
    row(
        Tab::Structure,
        80,
        "花括号",
        "Braces",
        &["curly braces", "大括号", "花括号"],
    )
    .command(r"\left\{")
    .template(r"\left\{\placeholder{}\right\}")
    .preview(r"\left\{x\right\}")
    .id("braces"),
    row(
        Tab::Physics,
        82,
        "反对易子",
        "Anticommutator",
        &["anticommutator", "反对易子"],
    )
    .template(r"\left\{\placeholder{},\placeholder{}\right\}")
    .preview(r"\{A,B\}")
    .id("anticommutator"),
];

/// `lfloor`
pub const FLOOR: &[Editor] = &[row(
    Tab::Structure,
    76,
    "下取整",
    "Floor",
    &["floor", "向下取整"],
)
.template(r"\left\lfloor\placeholder{}\right\rfloor")
.preview(r"\lfloor x\rfloor")
.id("floor")];

/// `lceil`
pub const CEIL: &[Editor] = &[row(
    Tab::Structure,
    76,
    "上取整",
    "Ceiling",
    &["ceil", "ceiling", "向上取整"],
)
.template(r"\left\lceil\placeholder{}\right\rceil")
.preview(r"\lceil x\rceil")
.id("ceil")];

/// `hat`
pub const HAT: &[Editor] = &[
    row(
        Tab::Structure,
        84,
        "帽子重音",
        "Hat accent",
        &["hat", "帽子", "重音"],
    )
    .template(r"\hat{\placeholder{}}")
    .preview(r"\hat{x}"),
    row(
        Tab::Matrix,
        84,
        "单位矢量",
        "Unit vector",
        &["unit vector", "单位矢量"],
    )
    .template(r"\hat{\mathbf{\placeholder{}}}")
    .preview(r"\hat{\mathbf{e}}")
    .id("unitvector"),
    row(Tab::Physics, 92, "哈密顿算符", "Hamiltonian operator", &[])
        .command(r"\hat{H}")
        .id("hamiltonian-operator"),
    row(Tab::Physics, 90, "动量算符", "Momentum operator", &[])
        .command(r"\hat{\mathbf{p}}")
        .id("momentum-operator"),
    row(
        Tab::Physics,
        88,
        "角动量算符",
        "Angular momentum operator",
        &[],
    )
    .command(r"\hat{\mathbf{L}}")
    .id("angular-momentum-operator"),
    row(Tab::Physics, 87, "自旋算符", "Spin operator", &[])
        .command(r"\hat{\mathbf{S}}")
        .id("spin-operator"),
];

/// `widehat`
pub const WIDEHAT: &[Editor] = &[row(
    Tab::Structure,
    78,
    "宽帽子重音",
    "Wide hat",
    &["wide hat", "宽帽子", "重音"],
)
.template(r"\widehat{\placeholder{}}")
.preview(r"\widehat{ABC}")];

/// `vec`
pub const VECTOR: &[Editor] = &[row(
    Tab::Structure,
    84,
    "向量箭头",
    "Vector accent",
    &["vector", "vec", "矢量", "向量", "箭头重音"],
)
.template(r"\vec{\placeholder{}}")
.preview(r"\vec{x}")
.id("vector")];

/// `tilde`
pub const TILDE: &[Editor] = &[row(
    Tab::Structure,
    83,
    "波浪重音",
    "Tilde accent",
    &["tilde", "波浪号", "重音"],
)
.template(r"\tilde{\placeholder{}}")
.preview(r"\tilde{x}")];

/// `widetilde`
pub const WIDETILDE: &[Editor] = &[row(
    Tab::Structure,
    77,
    "宽波浪重音",
    "Wide tilde",
    &["wide tilde", "宽波浪号", "重音"],
)
.template(r"\widetilde{\placeholder{}}")
.preview(r"\widetilde{ABC}")];

/// `dot`
pub const DOTACCENT: &[Editor] = &[
    row(
        Tab::Structure,
        80,
        "点重音",
        "Dot accent",
        &["dot", "点重音"],
    )
    .template(r"\dot{\placeholder{}}")
    .preview(r"\dot{x}")
    .id("dotaccent"),
    row(
        Tab::Physics,
        86,
        "时间一阶导",
        "Time derivative",
        &["dot derivative", "时间导数"],
    )
    .template(r"\dot{\placeholder{}}")
    .preview(r"\dot{x}")
    .id("timederivative"),
];

/// `ddot`
pub const DDOTACCENT: &[Editor] = &[
    row(
        Tab::Structure,
        79,
        "双点重音",
        "Double-dot accent",
        &["double dot", "ddot", "双点重音"],
    )
    .template(r"\ddot{\placeholder{}}")
    .preview(r"\ddot{x}")
    .id("ddotaccent"),
    row(
        Tab::Physics,
        84,
        "时间二阶导",
        "Second time derivative",
        &["double dot", "二阶时间导数"],
    )
    .template(r"\ddot{\placeholder{}}")
    .preview(r"\ddot{x}")
    .id("timesecond"),
];

/// `check`
pub const CHECKACCENT: &[Editor] = &[row(
    Tab::Structure,
    73,
    "倒帽重音",
    "Check accent",
    &["check accent", "倒帽", "重音"],
)
.template(r"\check{\placeholder{}}")
.preview(r"\check{x}")
.id("checkaccent")];

/// `breve`
pub const BREVEACCENT: &[Editor] = &[row(
    Tab::Structure,
    72,
    "短音重音",
    "Breve accent",
    &["breve", "短音", "重音"],
)
.template(r"\breve{\placeholder{}}")
.preview(r"\breve{x}")
.id("breveaccent")];

/// `acute`
pub const ACUTEACCENT: &[Editor] = &[row(
    Tab::Structure,
    71,
    "尖音重音",
    "Acute accent",
    &["acute", "尖音", "重音"],
)
.template(r"\acute{\placeholder{}}")
.preview(r"\acute{x}")
.id("acuteaccent")];

/// `grave`
pub const GRAVEACCENT: &[Editor] = &[row(
    Tab::Structure,
    70,
    "重音符",
    "Grave accent",
    &["grave", "重音符"],
)
.template(r"\grave{\placeholder{}}")
.preview(r"\grave{x}")
.id("graveaccent")];

/// `mathring`
pub const RINGACCENT: &[Editor] = &[row(
    Tab::Structure,
    69,
    "圆圈重音",
    "Ring accent",
    &["ring accent", "圆圈", "重音"],
)
.template(r"\mathring{\placeholder{}}")
.preview(r"\mathring{x}")
.id("ringaccent")];

/// `c`
pub const CEDILLA_ACCENT: &[Editor] = &[row(
    Tab::Structure,
    68,
    "下加软音符",
    "Cedilla accent",
    &["cedilla", "软音符", "重音"],
)
.template(r"\c{\placeholder{}}")
.preview(r"\c{c}")
.id("cedilla-accent")];

/// `cases`
pub const CASES: &[Editor] = &[row(Tab::Structure, 85, "分段函数", "Cases", &["cases", "piecewise", "分段函数"]).command(r"\begin{cases}").template(r"\begin{cases}\placeholder{} & \placeholder{} \\ \placeholder{} & \placeholder{}\end{cases}").preview(r"f(x)=\begin{cases}x&x>0\\0&x\leq0\end{cases}").id("cases"), row(Tab::Structure, 76, "三行分段函数", "Three-row cases", &["三行分段函数", "Three-row cases"]).command(r"\begin{cases}").template(r"\begin{cases}\placeholder{}\\\placeholder{}\\\placeholder{}\end{cases}").id("cases-three").variant()];

/// `boxed`
pub const BOXED: &[Editor] = &[row(
    Tab::Structure,
    70,
    "方框公式",
    "Boxed",
    &["boxed", "box", "方框"],
)
.template(r"\boxed{\placeholder{}}")
.preview(r"\boxed{x}")];

/// `|`
pub const DOUBLE_VERTICAL_BAR: &[Editor] = &[row(
    Tab::Structure,
    82,
    "双竖线",
    "Double vertical bar",
    &["double bar", "双竖线", "范数竖线"],
)
.preview(r"\Vert")
.id("double-vertical-bar")];

/// `Vert`
pub const VERT_DOUBLE: &[Editor] = &[row(
    Tab::Structure,
    81,
    "双竖线",
    "Double vertical bar",
    &["double bar", "norm delimiter", "双竖线", "范数界定符"],
)
.id("vert-double")];

/// `rVert`
pub const RIGHT_VERT_DOUBLE: &[Editor] = &[row(
    Tab::Structure,
    80,
    "右双竖线",
    "Right double vertical bar",
    &["right double bar", "右双竖线"],
)
.id("right-vert-double")];
