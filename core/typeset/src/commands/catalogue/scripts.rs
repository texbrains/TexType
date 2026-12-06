//! The catalogue rows of the script templates (x^{}, x_{}, {}^{}x ...): syntax, no entry of the table.

use crate::commands::{row, Editor, Tab};

pub const ROWS: &[Editor] = &[
    row(
        Tab::Structure,
        90,
        "上标",
        "Superscript",
        &["power", "superscript", "次方", "指数"],
    )
    .command("^")
    .template(r"^{\placeholder{}}")
    .preview("x^{n}")
    .id("power"),
    row(
        Tab::Structure,
        88,
        "下标",
        "Subscript",
        &["index", "subscript", "角标"],
    )
    .command("_")
    .template(r"_{\placeholder{}}")
    .preview("x_{i}")
    .id("subscript"),
    row(
        Tab::Physics,
        86,
        "角度",
        "Degree",
        &["degree", "度", "角度"],
    )
    .command(r"^\circ")
    .template(r"^{\circ}")
    .preview(r"30^{\circ}")
    .id("degree"),
    row(
        Tab::Structure,
        92,
        "前置上标",
        "Left superscript",
        &["left superscript", "prescript", "前置上标", "左上标"],
    )
    .command("{}^{}")
    .template(r"{}^{\placeholder{}}\placeholder{}")
    .preview("{}^{a}X")
    .id("left-upper-script"),
    row(
        Tab::Structure,
        92,
        "添加上标",
        "Add upper limit",
        &["upper limit", "superscript", "上限", "上标"],
    )
    .command("^{}")
    .template(r"\placeholder{}^{\placeholder{}}")
    .preview("X^{b}")
    .id("upper-script"),
    row(
        Tab::Structure,
        93,
        "前置上下标",
        "Left upper/lower scripts",
        &["left scripts", "prescript", "前置上下标", "左上下标"],
    )
    .command("{}_{}^{}")
    .template(r"{}_{\placeholder{}}^{\placeholder{}}\placeholder{}")
    .preview("{}_{a}^{b}X")
    .id("left-scripts"),
    row(
        Tab::Structure,
        96,
        "添加上下标",
        "Add upper/lower limits",
        &["limits", "scripts", "上下限", "上下标"],
    )
    .command("_{}^{}")
    .template(r"\placeholder{}_{\placeholder{}}^{\placeholder{}}")
    .preview("X_{a}^{b}")
    .id("scripts"),
    row(
        Tab::Structure,
        92,
        "前置下标",
        "Left subscript",
        &["left subscript", "prescript", "前置下标", "左下标"],
    )
    .command("{}_{}")
    .template(r"{}_{\placeholder{}}\placeholder{}")
    .preview("{}_{a}X")
    .id("left-lower-script"),
    row(
        Tab::Structure,
        92,
        "添加下标",
        "Add lower limit",
        &["lower limit", "subscript", "下限", "下标"],
    )
    .command("_{}")
    .template(r"\placeholder{}_{\placeholder{}}")
    .preview("X_{a}")
    .id("lower-script"),
    row(Tab::Matrix, 84, "转置", "Transpose", &["transpose", "转置"])
        .command(r"^{\mathsf{T}}")
        .id("transpose"),
    row(Tab::Matrix, 85, "逆矩阵", "Inverse", &["inverse", "逆矩阵"])
        .command("^{-1}")
        .id("inverse"),
];
