//! The catalogue rows of the entries first shown in the toolbar's tab of Greek letters.

use crate::commands::{row, Editor, Tab};

/// `alpha`
pub const ALPHA: &[Editor] = &[row(
    Tab::Greek,
    100,
    "阿尔法",
    "Alpha",
    &["alpha", "希腊字母"],
)];

/// `beta`
pub const BETA: &[Editor] = &[row(Tab::Greek, 98, "贝塔", "Beta", &["beta", "希腊字母"])];

/// `gamma`
pub const GAMMA: &[Editor] = &[row(Tab::Greek, 96, "伽马", "Gamma", &["gamma", "希腊字母"])];

/// `delta`
pub const DELTA: &[Editor] = &[
    row(Tab::Greek, 94, "德尔塔", "Delta", &["delta", "希腊字母"]),
    row(Tab::Physics, 84, "克罗内克符号", "Kronecker delta", &[])
        .command(r"\delta_{ij}")
        .id("kronecker-delta"),
];

/// `theta`
pub const THETA: &[Editor] = &[row(
    Tab::Greek,
    92,
    "西塔",
    "Theta",
    &["theta", "角度", "希腊字母"],
)];

/// `lambda`
pub const LAMBDA: &[Editor] = &[row(
    Tab::Greek,
    90,
    "拉姆达",
    "Lambda",
    &["lambda", "波长", "本征值"],
)];

/// `mu`
pub const MU: &[Editor] = &[
    row(Tab::Greek, 88, "缪", "Mu", &["mu", "希腊字母"]),
    row(Tab::Physics, 89, "真空磁导率", "Vacuum permeability", &[])
        .command(r"\mu_{0}")
        .id("mu0"),
];

/// `pi`
pub const PI: &[Editor] = &[row(
    Tab::Greek,
    100,
    "圆周率",
    "Pi",
    &["pi", "派", "圆周率"],
)];

/// `sigma`
pub const SIGMA: &[Editor] = &[row(
    Tab::Greek,
    86,
    "西格玛",
    "Sigma",
    &["sigma", "标准差", "希腊字母"],
)];

/// `omega`
pub const OMEGA: &[Editor] = &[row(
    Tab::Greek,
    84,
    "欧米伽",
    "Omega",
    &["omega", "角频率", "希腊字母"],
)];

/// `epsilon`
pub const EPSILON: &[Editor] = &[row(Tab::Greek, 82, "艾普西隆", "Epsilon", &[])];

/// `varepsilon`
pub const VAREPSILON: &[Editor] = &[
    row(Tab::Greek, 80, "变体艾普西隆", "Variant epsilon", &[]),
    row(Tab::Physics, 89, "真空介电常数", "Vacuum permittivity", &[])
        .command(r"\varepsilon_{0}")
        .id("epsilon0"),
    row(
        Tab::Physics,
        82,
        "列维-奇维塔符号",
        "Levi-Civita symbol",
        &[],
    )
    .command(r"\varepsilon_{ijk}")
    .id("levi-civita"),
];

/// `zeta`
pub const ZETA: &[Editor] = &[row(Tab::Greek, 78, "泽塔", "Zeta", &[])];

/// `eta`
pub const ETA: &[Editor] = &[row(Tab::Greek, 78, "伊塔", "Eta", &[])];

/// `vartheta`
pub const VARTHETA: &[Editor] = &[row(Tab::Greek, 78, "变体西塔", "Variant theta", &[])];

/// `iota`
pub const IOTA: &[Editor] = &[row(Tab::Greek, 76, "约塔", "Iota", &[])];

/// `kappa`
pub const KAPPA: &[Editor] = &[row(Tab::Greek, 80, "卡帕", "Kappa", &[])];

/// `nu`
pub const NU: &[Editor] = &[row(Tab::Greek, 79, "纽", "Nu", &[])];

/// `xi`
pub const XI: &[Editor] = &[row(Tab::Greek, 76, "克西", "Xi", &[])];

/// `rho`
pub const RHO: &[Editor] = &[row(Tab::Greek, 82, "柔", "Rho", &[])];

/// `varrho`
pub const VARRHO: &[Editor] = &[row(Tab::Greek, 72, "变体柔", "Variant rho", &[])];

/// `tau`
pub const TAU: &[Editor] = &[row(Tab::Greek, 81, "陶", "Tau", &[])];

/// `upsilon`
pub const UPSILON: &[Editor] = &[row(Tab::Greek, 70, "宇普西隆", "Upsilon", &[])];

/// `phi`
pub const PHI: &[Editor] = &[row(Tab::Greek, 86, "斐", "Phi", &[])];

/// `varphi`
pub const VARPHI: &[Editor] = &[row(Tab::Greek, 84, "变体斐", "Variant phi", &[])];

/// `chi`
pub const CHI: &[Editor] = &[row(Tab::Greek, 74, "希", "Chi", &[])];

/// `psi`
pub const PSI: &[Editor] = &[row(Tab::Greek, 84, "普赛", "Psi", &[])];

/// `Gamma`
pub const GAMMA_2: &[Editor] = &[row(Tab::Greek, 76, "大写伽马", "Gamma", &[])];

/// `Delta`
pub const DELTA_2: &[Editor] = &[row(Tab::Greek, 84, "大写德尔塔", "Delta", &[])];

/// `Theta`
pub const THETA_2: &[Editor] = &[row(Tab::Greek, 72, "大写西塔", "Theta", &[])];

/// `Lambda`
pub const LAMBDA_2: &[Editor] = &[row(Tab::Greek, 76, "大写拉姆达", "Lambda", &[])];

/// `Xi`
pub const XI_2: &[Editor] = &[row(Tab::Greek, 68, "大写克西", "Xi", &[])];

/// `Pi`
pub const PI_2: &[Editor] = &[row(Tab::Greek, 74, "大写派", "Pi", &[])];

/// `Sigma`
pub const SIGMA_2: &[Editor] = &[row(Tab::Greek, 78, "大写西格玛", "Sigma", &[])];

/// `Phi`
pub const PHI_2: &[Editor] = &[row(Tab::Greek, 76, "大写斐", "Phi", &[])];

/// `Psi`
pub const PSI_2: &[Editor] = &[row(Tab::Greek, 78, "大写普赛", "Psi", &[])];

/// `Omega`
pub const OMEGA_2: &[Editor] = &[row(Tab::Greek, 82, "大写欧米伽", "Omega", &[])];

/// `varpi`
pub const VARPI: &[Editor] = &[row(Tab::Greek, 73, "变体派", "Variant pi", &[])];

/// `varsigma`
pub const VARSIGMA: &[Editor] = &[row(Tab::Greek, 71, "末尾西格玛", "Final sigma", &[])];

/// `digamma`
pub const DIGAMMA: &[Editor] = &[row(Tab::Greek, 68, "双伽马", "Digamma", &[])];
