//! GenfracAtom, LeftRightAtom, BoxAtom, EncloseAtom, MiddleDelimAtom, SizedDelimAtom, OverunderAtom,
//! OperatorAtom, ExtensibleSymbolAtom and ChemAtom. Ported from the files of the same names in
//! ui/kernel/src/kernel/atoms/ (ChemAtom from latex-commands/mhchem.ts).

use serde_json::{Map, Value};

use super::simple::CreateOptions;
use crate::parse::atom::{
    AtomId, AtomKind, AtomOptions, BoxData, EncloseData, GenfracData, OverunderData, Tree,
};
use crate::parse::delimiters::right_delim_of;
use crate::parse::serialize::{
    body_to_latex, definition_serialize, supsub_to_latex, verbatim, ToLatexOptions,
};
use crate::parse::tokenizer::{join_latex, latex_command};
use crate::parse::types::{AtomType, BranchName, LatexValue, Limits, ParseMode, Style};

fn base(o: CreateOptions, type_: AtomType) -> AtomOptions {
    AtomOptions {
        type_: Some(type_),
        mode: o.mode,
        command: o.command,
        style: o.style,
        args: o.args,
        ..Default::default()
    }
}

fn put_str(m: &mut Map<String, Value>, k: &str, v: &Option<String>) {
    if let Some(v) = v {
        m.insert(k.into(), Value::String(v.clone()));
    }
}

fn put_truthy(m: &mut Map<String, Value>, k: &str, v: &Option<String>) {
    if let Some(v) = v.as_ref().filter(|v| !v.is_empty()) {
        m.insert(k.into(), Value::String(v.clone()));
    }
}

/// The options of a generalized fraction (genfrac.ts GenfracOptions).
#[derive(Clone, Debug, Default)]
pub struct GenfracOptions {
    pub continuous_fraction: Option<bool>,
    pub align: Option<String>,
    pub numer_prefix: Option<String>,
    pub denom_prefix: Option<String>,
    pub left_delim: Option<String>,
    pub right_delim: Option<String>,
    pub has_bar_line: Option<bool>,
    pub mathstyle_name: Option<String>,
    pub bar_thickness: Option<LatexValue>,
}

/// A fraction, binomial or any numerator over denominator, maybe with a bar and delimiters.
pub fn new_genfrac(
    tree: &mut Tree,
    o: CreateOptions,
    above: Vec<AtomId>,
    below: Vec<AtomId>,
    g: GenfracOptions,
) -> AtomId {
    let mut ao = base(o, AtomType::Genfrac);
    ao.display_contains_highlight = Some(true);
    let data = GenfracData {
        has_bar_line: g.has_bar_line.unwrap_or(true),
        left_delim: g.left_delim,
        right_delim: g.right_delim,
        continuous_fraction: g.continuous_fraction.unwrap_or(false),
        align: g.align.unwrap_or_else(|| "center".into()),
        numer_prefix: g.numer_prefix,
        denom_prefix: g.denom_prefix,
        mathstyle_name: g.mathstyle_name,
        bar_thickness: g.bar_thickness,
    };
    let id = tree.new_atom_kind(ao, AtomKind::Genfrac(Box::new(data)));
    tree.set_children(id, Some(&above), BranchName::Above);
    tree.set_children(id, Some(&below), BranchName::Below);
    id
}

pub fn genfrac_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Genfrac(g) = &tree.atom(id).kind {
        if g.continuous_fraction {
            m.insert("continuousFraction".into(), Value::Bool(true));
        }
        if g.align != "center" {
            m.insert("align".into(), Value::String(g.align.clone()));
        }
        put_truthy(&mut m, "numerPrefix", &g.numer_prefix);
        put_truthy(&mut m, "denomPrefix", &g.denom_prefix);
        put_truthy(&mut m, "leftDelim", &g.left_delim);
        put_truthy(&mut m, "rightDelim", &g.right_delim);
        if !g.has_bar_line {
            m.insert("hasBarLine".into(), Value::Bool(false));
        }
        put_truthy(&mut m, "mathstyleName", &g.mathstyle_name);
        if let Some(t) = &g.bar_thickness {
            m.insert("barThickness".into(), t.to_json());
        }
    }
    m
}

/// \left...\right (variant 'left...right'), \mleft...\mright, or a plain pair of fences (variant '').
pub fn new_leftright(
    tree: &mut Tree,
    variant: &str,
    body: &[AtomId],
    left_delim: &str,
    right_delim: &str,
    style: Option<Style>,
) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::LeftRight),
            style,
            display_contains_highlight: Some(true),
            ..Default::default()
        },
        AtomKind::LeftRight {
            variant: variant.into(),
            left_delim: Some(left_delim.into()),
            right_delim: Some(right_delim.into()),
        },
    );
    tree.set_children(id, Some(body), BranchName::Body);
    id
}

pub fn leftright_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::LeftRight {
        variant,
        left_delim,
        right_delim,
    } = &tree.atom(id).kind
    {
        if !variant.is_empty() {
            m.insert("variant".into(), Value::String(variant.clone()));
        }
        put_truthy(&mut m, "leftDelim", left_delim);
        put_truthy(&mut m, "rightDelim", right_delim);
    }
    m
}

pub fn leftright_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let AtomKind::LeftRight {
        variant,
        left_delim,
        right_delim,
    } = &tree.atom(id).kind
    else {
        return String::new();
    };
    let right = match right_delim.as_deref() {
        Some(r) if !r.is_empty() && r != "?" => r.to_string(),
        _ => {
            let left = left_delim.as_deref().unwrap_or(".");
            right_delim_of(left).unwrap_or(left).to_string()
        }
    };
    let body = body_to_latex(tree, id, options);
    let left = left_delim.clone().unwrap_or_else(|| ".".into());
    match variant.as_str() {
        "left...right" => join_latex(&["\\left", &left, &body, "\\right", &right]),
        "mleft...mright" => join_latex(&["\\mleft", &left, &body, "\\mright", &right]),
        _ => {
            let l = match left_delim.as_deref() {
                None | Some("") | Some(".") => "",
                Some(l) => l,
            };
            join_latex(&[l, &body, &right])
        }
    }
}

/// A box around a body: frame and background colors, padding, vertical offset, border.
pub fn new_box(
    tree: &mut Tree,
    mode: Option<ParseMode>,
    command: Option<String>,
    style: Option<Style>,
    body: Vec<AtomId>,
    d: BoxData,
) -> AtomId {
    tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Box),
            mode,
            command,
            style,
            body: Some(body),
            ..Default::default()
        },
        AtomKind::Box(Box::new(d)),
    )
}

pub fn box_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Box(b) = &tree.atom(id).kind {
        for (k, v) in [
            ("framecolor", &b.framecolor),
            ("backgroundcolor", &b.backgroundcolor),
            ("padding", &b.padding),
            ("offset", &b.offset),
        ] {
            if let Some(v) = v {
                m.insert(k.into(), v.to_json());
            }
        }
        put_str(&mut m, "border", &b.border);
    }
    m
}

/// \enclose, \cancel, \boxed...: notations drawn around the body.
pub fn new_enclose(
    tree: &mut Tree,
    command: &str,
    body: &[AtomId],
    mut notation: Vec<(String, bool)>,
    mut d: EncloseData,
    style: Style,
) -> AtomId {
    let set = |n: &mut Vec<(String, bool)>, k: &str, v: bool| {
        if let Some(e) = n.iter_mut().find(|(key, _)| key == k) {
            e.1 = v;
        } else {
            n.push((k.into(), v));
        }
    };
    let has = |n: &Vec<(String, bool)>, k: &str| n.iter().any(|(key, v)| key == k && *v);
    if has(&notation, "updiagonalarrow") {
        set(&mut notation, "updiagonalstrike", false);
    }
    if has(&notation, "box") {
        for k in ["left", "right", "bottom", "top"] {
            set(&mut notation, k, false);
        }
    }
    d.notation = notation;
    if d.shadow.is_none() {
        d.shadow = Some("none".into());
    }
    if d.stroke_width.as_deref().is_none_or(str::is_empty) {
        d.stroke_width = Some("0.06em".into());
    }
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Enclose),
            command: Some(command.into()),
            style: Some(style),
            ..Default::default()
        },
        AtomKind::Enclose(Box::new(d)),
    );
    tree.set_children(id, Some(body), BranchName::Body);
    tree.atom_mut(id).capture_selection = false;
    id
}

pub fn enclose_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Enclose(e) = &tree.atom(id).kind {
        let mut n = Map::new();
        for (k, v) in &e.notation {
            n.insert(k.clone(), Value::Bool(*v));
        }
        m.insert("notation".into(), Value::Object(n));
        put_str(&mut m, "shadow", &e.shadow);
        put_str(&mut m, "strokeWidth", &e.stroke_width);
        put_str(&mut m, "strokeStyle", &e.stroke_style);
        put_str(&mut m, "svgStrokeStyle", &e.svg_stroke_style);
        put_str(&mut m, "strokeColor", &e.stroke_color);
        put_str(&mut m, "borderStyle", &e.border_style);
        put_str(&mut m, "padding", &e.padding);
    }
    m
}

pub fn enclose_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    if let Some(v) = verbatim(tree, id, options) {
        return v;
    }
    if let Some(s) = definition_serialize(tree, id, options) {
        return s;
    }
    let a = tree.atom(id);
    let mut command = a.command.clone();
    // MathJax's \enclose writes its notations (cancel.sty's strikes do not)
    let enclose = a
        .command
        .strip_prefix('\\')
        .and_then(crate::commands::structure_of)
        == Some(&crate::commands::Structure::Enclose);
    if let (AtomKind::Enclose(e), true) = (&a.kind, enclose) {
        let keys: Vec<&str> = e.notation.iter().map(|(k, _)| k.as_str()).collect();
        command += &format!("{{{}}}", keys.join(" "));
        let mut style = String::new();
        let mut sep = "";
        if let Some(bg) = e
            .backgroundcolor
            .as_ref()
            .filter(|b| !b.is_empty() && *b != "transparent")
        {
            style += &format!("{sep}mathbackground=\"{bg}\"");
            sep = ",";
        }
        if let Some(sh) = e.shadow.as_ref().filter(|s| !s.is_empty() && *s != "auto") {
            style += &format!("{sep}shadow=\"{sh}\"");
            sep = ",";
        }
        if e.stroke_width.as_ref().is_some_and(|s| !s.is_empty())
            || e.stroke_style.as_deref() != Some("solid")
        {
            style += &format!("{sep}{}", e.border_style.as_deref().unwrap_or("undefined"));
        } else if let Some(c) = e
            .stroke_color
            .as_ref()
            .filter(|c| !c.is_empty() && *c != "currentColor")
        {
            style += &format!("{sep}mathcolor=\"{c}\"");
        }
        if !style.is_empty() {
            command += &format!("[{style}]");
        }
    }
    latex_command(&command, &[&body_to_latex(tree, id, options)])
}

/// \middle's delimiter (type 'delim').
pub fn new_middle_delim(tree: &mut Tree, o: CreateOptions, delim: &str, size: u8) -> AtomId {
    let id = tree.new_atom_kind(base(o, AtomType::Delim), AtomKind::MiddleDelim { size });
    tree.atom_mut(id).value = Some(delim.into());
    id
}

/// \bigl( and friends: a delimiter of a fixed size, its class `delim_type` (mopen, mclose, mrel, mord).
pub fn new_sized_delim(
    tree: &mut Tree,
    o: CreateOptions,
    delim: &str,
    delim_type: &str,
    size: u8,
) -> AtomId {
    let mut ao = base(o, AtomType::SizedDelim);
    ao.value = Some(delim.into());
    tree.new_atom_kind(
        ao,
        AtomKind::SizedDelim {
            delim_type: delim_type.into(),
            size,
        },
    )
}

pub fn delim_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    let a = tree.atom(id);
    match &a.kind {
        AtomKind::MiddleDelim { size } => {
            put_str(&mut m, "delim", &a.value);
            m.insert("size".into(), Value::from(*size));
        }
        AtomKind::SizedDelim { delim_type, size } => {
            put_str(&mut m, "delim", &a.value);
            m.insert("size".into(), Value::from(*size));
            m.insert("delimType".into(), Value::String(delim_type.clone()));
        }
        _ => {}
    }
    m
}

pub fn delim_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    if let Some(v) = verbatim(tree, id, options) {
        return v;
    }
    if let Some(s) = definition_serialize(tree, id, options) {
        return s;
    }
    let a = tree.atom(id);
    latex_command(&a.command, &[a.value.as_deref().unwrap_or("undefined")])
}

/// The options of OverunderAtom.
#[derive(Clone, Debug, Default)]
pub struct OverunderOptions {
    pub mode: Option<ParseMode>,
    pub command: Option<String>,
    pub style: Option<Style>,
    pub body: Option<Vec<AtomId>>,
    pub above: Option<Vec<AtomId>>,
    pub below: Option<Vec<AtomId>>,
    pub svg_body: Option<String>,
    pub svg_above: Option<String>,
    pub svg_below: Option<String>,
    pub skip_boundary: Option<bool>,
    pub box_type: Option<String>,
    pub supsub_placement: Option<Limits>,
    pub padded_body: Option<bool>,
    pub padded_labels: Option<bool>,
}

/// An annotation above or below a body (\overset, \underbrace, \xrightarrow...).
pub fn new_overunder(tree: &mut Tree, o: OverunderOptions) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Overunder),
            command: o.command,
            style: o.style,
            mode: o.mode,
            body: o.body,
            skip_boundary: Some(o.skip_boundary.unwrap_or(true)),
            ..Default::default()
        },
        AtomKind::Overunder(Box::new(OverunderData {
            svg_above: o.svg_above,
            svg_below: o.svg_below,
            svg_body: o.svg_body,
            box_type: o.box_type.unwrap_or_else(|| "ord".into()),
            padded_body: o.padded_body.unwrap_or(false),
            padded_labels: o.padded_labels.unwrap_or(false),
        })),
    );
    tree.atom_mut(id).subsup_placement = o.supsub_placement;
    tree.set_children(id, o.above.as_deref(), BranchName::Above);
    tree.set_children(id, o.below.as_deref(), BranchName::Below);
    id
}

pub fn overunder_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    let a = tree.atom(id);
    if let AtomKind::Overunder(o) = &a.kind {
        if !a.skip_boundary {
            m.insert("skipBoundary".into(), Value::Bool(false));
        }
        if let Some(p) = a.subsup_placement {
            m.insert("subsupPlacement".into(), Value::String(p.as_str().into()));
        }
        put_truthy(&mut m, "svgAbove", &o.svg_above);
        put_truthy(&mut m, "svgBelow", &o.svg_below);
        put_truthy(&mut m, "svgBody", &o.svg_body);
        if o.box_type != "ord" {
            m.insert("boxType".into(), Value::String(o.box_type.clone()));
        }
        if o.padded_body {
            m.insert("paddedBody".into(), Value::Bool(true));
        }
        if o.padded_labels {
            m.insert("paddedLabels".into(), Value::Bool(true));
        }
    }
    m
}

/// An operator set as text (\sin, \operatorname) or an extensible symbol (\int, \sum): its symbol is the value.
pub fn new_operator(
    tree: &mut Tree,
    symbol: &str,
    o: CreateOptions,
    is_function: bool,
    variant: Option<String>,
    variant_style: Option<String>,
    limits: Option<Limits>,
) -> AtomId {
    let mut ao = base(o, AtomType::Operator);
    ao.is_function = is_function;
    let id = tree.new_atom_kind(
        ao,
        AtomKind::Operator {
            variant,
            variant_style,
        },
    );
    let a = tree.atom_mut(id);
    a.value = Some(symbol.into());
    a.subsup_placement = limits;
    id
}

pub fn new_extensible_symbol(
    tree: &mut Tree,
    symbol: &str,
    o: CreateOptions,
    is_function: bool,
    variant: Option<String>,
    limits: Option<Limits>,
) -> AtomId {
    let mut ao = base(o, AtomType::ExtensibleSymbol);
    ao.is_function = is_function;
    let id = tree.new_atom_kind(ao, AtomKind::ExtensibleSymbol { variant });
    let a = tree.atom_mut(id);
    a.value = Some(symbol.into());
    a.subsup_placement = limits;
    id
}

pub fn operator_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    let a = tree.atom(id);
    match &a.kind {
        AtomKind::Operator {
            variant,
            variant_style,
        } => {
            put_truthy(&mut m, "variant", variant);
            put_truthy(&mut m, "variantStyle", variant_style);
        }
        AtomKind::ExtensibleSymbol { variant } => put_truthy(&mut m, "variant", variant),
        _ => {}
    }
    if let Some(p) = a.subsup_placement {
        m.insert("limits".into(), Value::String(p.as_str().into()));
    }
    put_truthy(&mut m, "symbol", &a.value);
    m
}

pub fn operator_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    if let Some(v) = verbatim(tree, id, options) {
        return v;
    }
    if let Some(s) = definition_serialize(tree, id, options) {
        return s;
    }
    let a = tree.atom(id);
    let mut result = vec![a.command.clone()];
    if a.explicit_subsup_placement {
        match a.subsup_placement {
            Some(Limits::OverUnder) => result.push("\\limits".into()),
            Some(Limits::Adjacent) => result.push("\\nolimits".into()),
            Some(Limits::Auto) => result.push("\\displaylimits".into()),
            None => {}
        }
    }
    result.push(supsub_to_latex(tree, id, options));
    join_latex(&result)
}

/// A chemical formula (\ce, \pu): `body` is the parsed TeX of mhchem's reading; the verbatim LaTeX stays
/// `command{arg}` whatever happens to the atom.
pub fn new_chem(tree: &mut Tree, command: &str, arg: &str, body: Vec<AtomId>) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions::typed(AtomType::Chem),
        AtomKind::Chem { arg: arg.into() },
    );
    tree.set_children(id, Some(&body), BranchName::Body);
    let a = tree.atom_mut(id);
    a.verbatim_latex = Some(format!("{command}{{{arg}}}"));
    a.verbatim_locked = true;
    a.capture_selection = true;
    id
}

pub fn chem_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Chem { arg } = &tree.atom(id).kind {
        m.insert("arg".into(), Value::String(arg.clone()));
    }
    m
}
