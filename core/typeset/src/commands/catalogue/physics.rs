//! The catalogue rows of the entries first shown in the toolbar's tab of physics.

use crate::commands::{row, Editor, Tab};

/// `hbar`
pub const HBAR: &[Editor] = &[row(
    Tab::Physics,
    100,
    "约化普朗克常数",
    "Reduced Planck constant",
    &["hbar", "planck", "普朗克常数", "量子"],
)];

/// `langle`
pub const BRA: &[Editor] = &[
    row(
        Tab::Physics,
        92,
        "左矢",
        "Bra",
        &["bra", "狄拉克", "量子态"],
    )
    .template(r"\langle\placeholder{}|")
    .preview(r"\langle\psi|")
    .id("bra"),
    row(
        Tab::Structure,
        77,
        "尖括号",
        "Angle brackets",
        &["angle brackets", "尖括号"],
    )
    .template(r"\left\langle\placeholder{}\right\rangle")
    .preview(r"\langle x\rangle")
    .id("anglebrackets"),
    row(
        Tab::Physics,
        90,
        "期望值",
        "Expectation value",
        &["expectation", "期望值"],
    )
    .template(r"\left\langle\placeholder{}\right\rangle")
    .preview(r"\langle A\rangle")
    .id("expectation"),
    row(
        Tab::Physics,
        92,
        "内积",
        "Bra-ket",
        &["braket", "inner product", "内积", "狄拉克"],
    )
    .template(r"\braket{\placeholder{}}{\placeholder{}}")
    .preview(r"\braket{\phi}{\psi}")
    .id("braket"),
    row(
        Tab::Physics,
        90,
        "矩阵元",
        "Matrix element",
        &["matrix element", "矩阵元", "量子力学"],
    )
    .command(r"\langle\phi|\hat A|\psi\rangle")
    .template(r"\mel{\placeholder{}}{\placeholder{}}{\placeholder{}}")
    .preview(r"\mel{\phi}{\hat A}{\psi}")
    .id("matrixelement"),
    row(
        Tab::Physics,
        89,
        "算符期望值",
        "Operator expectation",
        &["operator expectation", "期望值", "算符"],
    )
    .command(r"\langle\psi|\hat A|\psi\rangle")
    .template(r"\mel{\placeholder{}}{\placeholder{}}{\placeholder{}}")
    .preview(r"\mel{\psi}{\hat A}{\psi}")
    .id("expectation-operator"),
];

/// `rangle`
pub const KET: &[Editor] = &[row(
    Tab::Physics,
    92,
    "右矢",
    "Ket",
    &["ket", "狄拉克", "量子态"],
)
.template(r"|\placeholder{}\rangle")
.preview(r"|\psi\rangle")
.id("ket")];

/// `bra`
pub const SHORTCUT_BRA: &[Editor] = &[row(
    Tab::Physics,
    90,
    "Bra 简称",
    "Bra shorthand",
    &["bra", "physics", "狄拉克"],
)
.template(r"\bra{\placeholder{}}")
.preview(r"\bra{\psi}")
.id("shortcut-bra")];

/// `ket`
pub const SHORTCUT_KET: &[Editor] = &[row(
    Tab::Physics,
    90,
    "Ket 简称",
    "Ket shorthand",
    &["ket", "physics", "狄拉克"],
)
.template(r"\ket{\placeholder{}}")
.preview(r"\ket{\psi}")
.id("shortcut-ket")];

/// `expval`
pub const SHORTCUT_EXPVAL: &[Editor] = &[row(
    Tab::Physics,
    84,
    "期望值简称",
    "Expectation shorthand",
    &["expval", "physics", "期望值"],
)
.template(r"\expval{\placeholder{}}")
.preview(r"\expval{A}")
.id("shortcut-expval")];

/// `vb`
pub const SHORTCUT_VB: &[Editor] = &[row(
    Tab::Physics,
    84,
    "粗向量简称",
    "Bold vector shorthand",
    &["vb", "physics", "向量", "简称"],
)
.template(r"\vb{\placeholder{}}")
.preview(r"\vb{v}")
.id("shortcut-vb")];

/// `va`
pub const SHORTCUT_VA: &[Editor] = &[row(
    Tab::Physics,
    82,
    "箭头粗向量简称",
    "Arrow vector shorthand",
    &["va", "physics", "向量", "简称"],
)
.template(r"\va{\placeholder{}}")
.preview(r"\va{v}")
.id("shortcut-va")];

/// `vu`
pub const SHORTCUT_VU: &[Editor] = &[row(
    Tab::Physics,
    82,
    "单位向量简称",
    "Unit vector shorthand",
    &["vu", "physics", "单位向量", "简称"],
)
.template(r"\vu{\placeholder{}}")
.preview(r"\vu{e}")
.id("shortcut-vu")];

/// `comm`
pub const SHORTCUT_COMM: &[Editor] = &[row(
    Tab::Physics,
    84,
    "对易子简称",
    "Commutator shorthand",
    &["comm", "physics", "对易子"],
)
.template(r"\comm{\placeholder{}}{\placeholder{}}")
.preview(r"\comm{A}{B}")
.id("shortcut-comm")];

/// `acomm`
pub const SHORTCUT_ACOMM: &[Editor] = &[row(
    Tab::Physics,
    80,
    "反对易子简称",
    "Anticommutator shorthand",
    &["acomm", "physics", "反对易子"],
)
.template(r"\acomm{\placeholder{}}{\placeholder{}}")
.preview(r"\acomm{A}{B}")
.id("shortcut-acomm")];

/// `pb`
pub const SHORTCUT_PB: &[Editor] = &[row(
    Tab::Physics,
    78,
    "泊松括号简称",
    "Poisson bracket shorthand",
    &["pb", "physics", "泊松括号"],
)
.template(r"\pb{\placeholder{}}{\placeholder{}}")
.preview(r"\pb{f}{g}")
.id("shortcut-pb")];

/// `braket`
pub const SHORTCUT_BRAKET: &[Editor] = &[row(
    Tab::Physics,
    88,
    "内积简称",
    "Bra-ket shorthand",
    &["braket", "physics", "内积"],
)
.template(r"\braket{\placeholder{}}{\placeholder{}}")
.preview(r"\braket{\phi}{\psi}")
.id("shortcut-braket")];

/// `ketbra`
pub const SHORTCUT_KETBRA: &[Editor] = &[row(
    Tab::Physics,
    86,
    "外积简称",
    "Ket-bra shorthand",
    &["ketbra", "physics", "外积"],
)
.template(r"\ketbra{\placeholder{}}{\placeholder{}}")
.preview(r"\ketbra{\psi}{\phi}")
.id("shortcut-ketbra")];

/// `mel`
pub const SHORTCUT_MEL: &[Editor] = &[row(
    Tab::Physics,
    86,
    "矩阵元简称",
    "Matrix element shorthand",
    &["mel", "physics", "矩阵元"],
)
.template(r"\mel{\placeholder{}}{\placeholder{}}{\placeholder{}}")
.preview(r"\mel{\phi}{A}{\psi}")
.id("shortcut-mel")];

/// `h`
pub const PLANCK: &[Editor] =
    &[row(Tab::Physics, 88, "普朗克常数", "Planck constant", &[]).id("planck")];

/// `k`
pub const KB: &[Editor] = &[
    row(Tab::Physics, 91, "玻尔兹曼常数", "Boltzmann constant", &[])
        .command(r"k_{\mathrm{B}}")
        .id("kb"),
];

/// `c`
pub const LIGHTSPEED: &[Editor] =
    &[row(Tab::Physics, 86, "光速", "Speed of light", &[]).id("lightspeed")];

/// `e`
pub const ELECTRONCHARGE: &[Editor] =
    &[row(Tab::Physics, 84, "元电荷", "Elementary charge", &[]).id("electroncharge")];

/// `dagger`
pub const DAGGER: &[Editor] = &[row(Tab::Physics, 84, "厄米共轭符号", "Dagger", &[])];

/// `ddagger`
pub const DDAGGER: &[Editor] = &[row(Tab::Physics, 72, "双剑号", "Double dagger", &[])];

/// `otimes`
pub const TENSORPRODUCT: &[Editor] =
    &[row(Tab::Physics, 88, "张量积", "Tensor product", &[]).id("tensorproduct")];

/// `oplus`
pub const DIRECTSUM: &[Editor] =
    &[row(Tab::Physics, 82, "直和", "Direct sum", &[]).id("directsum")];

/// `g`
pub const METRIC_TENSOR: &[Editor] = &[row(Tab::Physics, 81, "度规张量", "Metric tensor", &[])
    .command(r"g_{\mu\nu}")
    .id("metric-tensor")];

/// `square`
pub const DALEMBERTIAN: &[Editor] =
    &[
        row(Tab::Physics, 80, "达朗贝尔算符", "D'Alembert operator", &[])
            .command(r"\Box")
            .id("dalembertian"),
    ];

/// `ell`
pub const REDUCED_COMPTON: &[Editor] =
    &[row(Tab::Physics, 68, "手写小写椭圆符号", "Script ell", &[]).id("reduced-compton")];

/// `quantity`
pub const PHYSICS_QUANTITY: &[Editor] = &[row(
    Tab::Physics,
    82,
    "自适应花括号",
    "Physics braces",
    &["quantity", "physics", "物理", "quantity"],
)
.template(r"\quantity{\placeholder{}}")
.preview(r"\quantity{x}")
.id("physics-quantity")];

/// `pqty`
pub const PHYSICS_PQTY: &[Editor] = &[row(
    Tab::Physics,
    82,
    "物理圆括号",
    "Physics parentheses",
    &["pqty", "physics", "物理", "pqty"],
)
.template(r"\pqty{\placeholder{}}")
.preview(r"\pqty{x}")
.id("physics-pqty")];

/// `bqty`
pub const PHYSICS_BQTY: &[Editor] = &[row(
    Tab::Physics,
    81,
    "物理方括号",
    "Physics brackets",
    &["bqty", "physics", "物理", "bqty"],
)
.template(r"\bqty{\placeholder{}}")
.preview(r"\bqty{x}")
.id("physics-bqty")];

/// `vqty`
pub const PHYSICS_VQTY: &[Editor] = &[row(
    Tab::Physics,
    80,
    "物理绝对值",
    "Physics absolute value",
    &["vqty", "physics", "物理", "vqty"],
)
.template(r"\vqty{\placeholder{}}")
.preview(r"\vqty{x}")
.id("physics-vqty")];

/// `pmqty`
pub const PHYSICS_PMQTY: &[Editor] = &[row(
    Tab::Physics,
    79,
    "圆括号矩阵",
    "Physics parenthesized matrix",
    &["pmqty", "physics", "物理", "pmqty"],
)
.template(r"\pmqty{\placeholder{}&\placeholder{}\\\placeholder{}&\placeholder{}}")
.preview(r"\pmqty{a&b\\c&d}")
.id("physics-pmqty")];

/// `bmqty`
pub const PHYSICS_BMQTY: &[Editor] = &[row(
    Tab::Physics,
    78,
    "方括号矩阵",
    "Physics bracketed matrix",
    &["bmqty", "physics", "物理", "bmqty"],
)
.template(r"\bmqty{\placeholder{}&\placeholder{}\\\placeholder{}&\placeholder{}}")
.preview(r"\bmqty{a&b\\c&d}")
.id("physics-bmqty")];

/// `vmqty`
pub const PHYSICS_VMQTY: &[Editor] = &[row(
    Tab::Physics,
    77,
    "行列式矩阵",
    "Physics determinant matrix",
    &["vmqty", "physics", "物理", "vmqty"],
)
.template(r"\vmqty{\placeholder{}&\placeholder{}\\\placeholder{}&\placeholder{}}")
.preview(r"\vmqty{a&b\\c&d}")
.id("physics-vmqty")];

/// `spmqty`
pub const PHYSICS_SPMQTY: &[Editor] = &[row(
    Tab::Physics,
    76,
    "小圆括号矩阵",
    "Small physics matrix",
    &["spmqty", "physics", "物理", "spmqty"],
)
.template(r"\spmqty{\placeholder{}&\placeholder{}}")
.preview(r"\spmqty{a&b}")
.id("physics-spmqty")];

/// `sbmqty`
pub const PHYSICS_SBMQTY: &[Editor] = &[row(
    Tab::Physics,
    75,
    "小方括号矩阵",
    "Small bracketed matrix",
    &["sbmqty", "physics", "物理", "sbmqty"],
)
.template(r"\sbmqty{\placeholder{}&\placeholder{}}")
.preview(r"\sbmqty{a&b}")
.id("physics-sbmqty")];

/// `order`
pub const PHYSICS_ORDER: &[Editor] = &[row(
    Tab::Physics,
    85,
    "大 O 记号",
    "Order notation",
    &["order", "physics", "物理", "order"],
)
.template(r"\order{\placeholder{}}")
.preview(r"\order{x}")
.id("physics-order")];

/// `eval`
pub const PHYSICS_EVAL: &[Editor] = &[row(
    Tab::Physics,
    84,
    "代入求值",
    "Evaluate at",
    &["eval", "physics", "物理", "eval"],
)
.template(r"\eval{\placeholder{}}_{\placeholder{}}")
.preview(r"\eval{x}_0")
.id("physics-eval")];

/// `dotproduct`
pub const PHYSICS_DOTPRODUCT: &[Editor] = &[row(
    Tab::Physics,
    88,
    "向量点积",
    "Vector dot product",
    &["dotproduct", "physics", "物理", "dotproduct"],
)
.preview(r"a\dotproduct b")
.id("physics-dotproduct")];

/// `crossproduct`
pub const PHYSICS_CROSSPRODUCT: &[Editor] = &[row(
    Tab::Physics,
    87,
    "向量叉积",
    "Vector cross product",
    &["crossproduct", "physics", "物理", "crossproduct"],
)
.preview(r"a\crossproduct b")
.id("physics-crossproduct")];

/// `vnabla`
pub const PHYSICS_VNABLA: &[Editor] = &[row(
    Tab::Physics,
    83,
    "粗体 Nabla",
    "Bold nabla",
    &["vnabla", "physics", "物理", "vnabla"],
)
.preview(r"\vnabla f")
.id("physics-vnabla")];

/// `principalvalue`
pub const PHYSICS_PRINCIPALVALUE: &[Editor] = &[row(
    Tab::Physics,
    77,
    "柯西主值",
    "Principal value",
    &["principalvalue", "physics", "物理", "principalvalue"],
)
.preview(r"\principalvalue\int")
.id("physics-principalvalue")];

/// `Trace`
pub const PHYSICS_TRACE: &[Editor] = &[row(
    Tab::Physics,
    73,
    "大写迹",
    "Capital trace",
    &["Trace", "physics", "物理", "Trace"],
)
.id("physics-Trace")];

/// `erf`
pub const PHYSICS_ERF: &[Editor] = &[row(
    Tab::Physics,
    72,
    "误差函数",
    "Error function",
    &["erf", "physics", "物理", "erf"],
)
.id("physics-erf")];

/// `Residue`
pub const PHYSICS_RESIDUE: &[Editor] = &[row(
    Tab::Physics,
    71,
    "留数算子",
    "Residue operator",
    &["Residue", "physics", "物理", "Residue"],
)
.id("physics-Residue")];

/// `derivative`
pub const PHYSICS_DERIVATIVE: &[Editor] = &[row(
    Tab::Physics,
    86,
    "physics 导数",
    "Physics derivative",
    &["derivative", "physics", "物理", "derivative"],
)
.template(r"\derivative{\placeholder{}}{\placeholder{}}")
.preview(r"\derivative{f}{x}")
.id("physics-derivative")];

/// `partialderivative`
pub const PHYSICS_PARTIALDERIVATIVE: &[Editor] = &[row(
    Tab::Physics,
    85,
    "physics 偏导",
    "Physics partial derivative",
    &["partialderivative", "physics", "物理", "partialderivative"],
)
.template(r"\partialderivative{\placeholder{}}{\placeholder{}}")
.preview(r"\partialderivative{f}{x}")
.id("physics-partialderivative")];

/// `functionalderivative`
pub const PHYSICS_FUNCTIONALDERIVATIVE: &[Editor] = &[row(
    Tab::Physics,
    82,
    "泛函导数",
    "Functional derivative",
    &[
        "functionalderivative",
        "physics",
        "物理",
        "functionalderivative",
    ],
)
.template(r"\functionalderivative{\placeholder{}}{\placeholder{}}")
.preview(r"\functionalderivative{F}{f}")
.id("physics-functionalderivative")];

/// `variation`
pub const PHYSICS_VARIATION: &[Editor] = &[row(
    Tab::Physics,
    78,
    "变分符号",
    "Variation",
    &["variation", "physics", "物理", "variation"],
)
.preview(r"\variation x")
.id("physics-variation")];

/// `vev`
pub const PHYSICS_VEV: &[Editor] = &[row(
    Tab::Physics,
    83,
    "真空期望值",
    "Vacuum expectation",
    &["vev", "physics", "物理", "vev"],
)
.template(r"\vev{\placeholder{}}")
.preview(r"\vev{A}")
.id("physics-vev")];

/// `flatfrac`
pub const PHYSICS_FLATFRAC: &[Editor] = &[row(
    Tab::Physics,
    74,
    "斜线分式",
    "Physics flat fraction",
    &["flatfrac", "physics", "物理", "flatfrac"],
)
.template(r"\flatfrac{\placeholder{}}{\placeholder{}}")
.preview(r"\flatfrac{a}{b}")
.id("physics-flatfrac")];

/// `varE`
pub const PHYSICS_VARE: &[Editor] = &[row(
    Tab::Physics,
    74,
    "花体电场 E",
    "Calligraphic E",
    &["varE", "physics", "物理", "varE"],
)
.id("physics-varE")];

/// `ordersymbol`
pub const PHYSICS_ORDERSYMBOL: &[Editor] = &[row(
    Tab::Physics,
    70,
    "大 O 符号",
    "Order symbol",
    &["ordersymbol", "physics", "物理", "ordersymbol"],
)
.id("physics-ordersymbol")];
