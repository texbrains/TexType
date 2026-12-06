//! The catalogue rows of the entries first shown in the toolbar's tab of arrows.

use crate::commands::{row, Editor, Tab};

/// `rightarrow`
pub const TO: &[Editor] = &[
    row(
        Tab::Arrow,
        100,
        "趋于",
        "To",
        &["to", "right arrow", "趋于", "箭头"],
    )
    .command(r"\to"),
    row(
        Tab::Arrow,
        96,
        "右箭头",
        "Right arrow",
        &["right arrow", "右箭头"],
    ),
];

/// `leftarrow`
pub const LEFTARROW: &[Editor] = &[row(
    Tab::Arrow,
    94,
    "左箭头",
    "Left arrow",
    &["left arrow", "左箭头"],
)];

/// `leftrightarrow`
pub const LEFTRIGHTARROW: &[Editor] = &[row(
    Tab::Arrow,
    88,
    "双向箭头",
    "Both ways",
    &["both arrow", "双向箭头"],
)];

/// `Rightarrow`
pub const RIGHTARROW: &[Editor] = &[row(
    Tab::Arrow,
    90,
    "推出",
    "Implies",
    &["implies", "推出", "蕴含"],
)];

/// `uparrow`
pub const UPARROW: &[Editor] = &[row(Tab::Arrow, 84, "上箭头", "Up arrow", &[])];

/// `downarrow`
pub const DOWNARROW: &[Editor] = &[row(Tab::Arrow, 84, "下箭头", "Down arrow", &[])];

/// `updownarrow`
pub const UPDOWNARROW: &[Editor] = &[row(Tab::Arrow, 76, "上下箭头", "Up-down arrow", &[])];

/// `Leftarrow`
pub const LEFTARROW_2: &[Editor] = &[row(Tab::Arrow, 82, "左双线箭头", "Left double arrow", &[])];

/// `Leftrightarrow`
pub const LEFTRIGHTARROW_2: &[Editor] = &[row(Tab::Arrow, 88, "等价箭头", "If and only if", &[])];

/// `mapsto`
pub const MAPSTO: &[Editor] = &[row(Tab::Arrow, 86, "映射到", "Maps to", &[])];

/// `longrightarrow`
pub const LONGRIGHTARROW: &[Editor] = &[row(Tab::Arrow, 78, "长右箭头", "Long right arrow", &[])];

/// `longleftarrow`
pub const LONGLEFTARROW: &[Editor] = &[row(Tab::Arrow, 76, "长左箭头", "Long left arrow", &[])];

/// `hookrightarrow`
pub const HOOKRIGHTARROW: &[Editor] = &[row(Tab::Arrow, 72, "右钩箭头", "Right hook arrow", &[])];

/// `rightharpoonup`
pub const RIGHTHARPOONUP: &[Editor] = &[row(Tab::Arrow, 70, "右鱼叉箭头", "Right harpoon", &[])];

/// `leftharpoonup`
pub const LEFTHARPOONUP: &[Editor] = &[row(Tab::Arrow, 70, "左鱼叉箭头", "Left harpoon", &[])];

/// `rightleftarrows`
pub const RIGHTLEFTARROWS: &[Editor] = &[row(
    Tab::Arrow,
    78,
    "可逆反应箭头",
    "Equilibrium arrows",
    &[],
)];

/// `longleftrightarrow`
pub const LONGLEFTRIGHTARROW: &[Editor] = &[row(
    Tab::Arrow,
    78,
    "长双向箭头",
    "Long left-right arrow",
    &[],
)];

/// `Longrightarrow`
pub const LONGRIGHTARROW_2: &[Editor] = &[row(
    Tab::Arrow,
    82,
    "长右双线箭头",
    "Long right double arrow",
    &[],
)];

/// `Longleftarrow`
pub const LONGLEFTARROW_2: &[Editor] = &[row(
    Tab::Arrow,
    80,
    "长左双线箭头",
    "Long left double arrow",
    &[],
)];

/// `Longleftrightarrow`
pub const LONGLEFTRIGHTARROW_2: &[Editor] = &[row(
    Tab::Arrow,
    84,
    "长等价箭头",
    "Long equivalence arrow",
    &[],
)];

/// `longmapsto`
pub const LONGMAPSTO: &[Editor] = &[row(Tab::Arrow, 76, "长映射箭头", "Long maps-to arrow", &[])];

/// `hookleftarrow`
pub const HOOKLEFTARROW: &[Editor] = &[row(Tab::Arrow, 72, "左钩箭头", "Left hook arrow", &[])];

/// `rightharpoondown`
pub const RIGHTHARPOONDOWN: &[Editor] = &[row(
    Tab::Arrow,
    69,
    "右下鱼叉箭头",
    "Right harpoon down",
    &[],
)];

/// `leftharpoondown`
pub const LEFTHARPOONDOWN: &[Editor] = &[row(
    Tab::Arrow,
    69,
    "左下鱼叉箭头",
    "Left harpoon down",
    &[],
)];

/// `rightleftharpoons`
pub const RIGHTLEFTHARPOONS: &[Editor] = &[row(
    Tab::Arrow,
    79,
    "右左鱼叉对",
    "Right-left harpoons",
    &[],
)];

/// `leftrightharpoons`
pub const LEFTRIGHTHARPOONS: &[Editor] = &[row(
    Tab::Arrow,
    77,
    "左右鱼叉对",
    "Left-right harpoons",
    &[],
)];

/// `nearrow`
pub const NEARROW: &[Editor] = &[row(Tab::Arrow, 68, "右上箭头", "North-east arrow", &[])];

/// `nwarrow`
pub const NWARROW: &[Editor] = &[row(Tab::Arrow, 68, "左上箭头", "North-west arrow", &[])];

/// `searrow`
pub const SEARROW: &[Editor] = &[row(Tab::Arrow, 68, "右下箭头", "South-east arrow", &[])];

/// `swarrow`
pub const SWARROW: &[Editor] = &[row(Tab::Arrow, 68, "左下箭头", "South-west arrow", &[])];

/// `circlearrowright`
pub const CIRCLEARROWRIGHT: &[Editor] = &[row(
    Tab::Arrow,
    66,
    "顺时针循环箭头",
    "Clockwise circular arrow",
    &[],
)];

/// `circlearrowleft`
pub const CIRCLEARROWLEFT: &[Editor] = &[row(
    Tab::Arrow,
    66,
    "逆时针循环箭头",
    "Counterclockwise circular arrow",
    &[],
)];

/// `rightsquigarrow`
pub const RIGHTSQUIGARROW: &[Editor] = &[row(
    Tab::Arrow,
    70,
    "波浪右箭头",
    "Squiggly right arrow",
    &[],
)];

/// `twoheadrightarrow`
pub const TWOHEADRIGHTARROW: &[Editor] = &[row(
    Tab::Arrow,
    70,
    "双头右箭头",
    "Two-headed right arrow",
    &[],
)];

/// `twoheadleftarrow`
pub const TWOHEADLEFTARROW: &[Editor] = &[row(
    Tab::Arrow,
    70,
    "双头左箭头",
    "Two-headed left arrow",
    &[],
)];
