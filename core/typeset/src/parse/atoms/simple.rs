//! The small atom classes: ErrorAtom, GroupAtom, TextAtom, SubsupAtom, CompositionAtom, LatexAtom,
//! LatexGroupAtom, AccentAtom, SurdAtom, PhantomAtom, OverlapAtom, TooltipAtom, SpacingAtom.
//! Ported from the files of the same names in ui/kernel/src/kernel/atoms/.

use serde_json::{Map, Value};

use crate::parse::atom::{AtomId, AtomKind, AtomOptions, Tree};
use crate::parse::js::num;
use crate::parse::registers::serialize_latex_value;
use crate::parse::serialize::{body_to_latex, ToLatexOptions};
use crate::parse::types::{AtomType, BranchName, LatexValue, Limits, ParseMode, Style, ValueKind};

/// An unknown command (or other syntax error): its verbatim LaTeX is the command.
pub fn new_error(tree: &mut Tree, value: &str) -> AtomId {
    tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Error),
            value: Some(value.into()),
            command: Some(value.into()),
            mode: Some(ParseMode::Math),
            verbatim_latex: Some(value.into()),
            ..Default::default()
        },
        AtomKind::Error,
    )
}

/// A `{...}` group (a French decimal comma `{,}` captures the selection).
pub fn new_group(tree: &mut Tree, body: &[AtomId], mode: ParseMode) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Group),
            mode: Some(mode),
            ..Default::default()
        },
        AtomKind::Group,
    );
    tree.set_children(id, Some(body), BranchName::Body);
    let comma = body.len() == 1 && tree.atom(body[0]).command == ",";
    let a = tree.atom_mut(id);
    a.skip_boundary = true;
    a.display_contains_highlight = false;
    if comma {
        a.capture_selection = true;
    }
    id
}

/// A character in text mode. Its verbatim LaTeX is set, then dropped by the style it is given (as in the
/// original).
pub fn new_text(tree: &mut Tree, command: &str, value: &str, style: &Style) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Text),
            command: Some(command.into()),
            mode: Some(ParseMode::Text),
            display_contains_highlight: Some(true),
            ..Default::default()
        },
        AtomKind::Text,
    );
    let a = tree.atom_mut(id);
    a.value = Some(value.into());
    a.verbatim_latex = Some(value.into());
    tree.apply_style(id, style, false);
    id
}

/// A carrier for a superscript or subscript with no base.
pub fn new_subsup(tree: &mut Tree, style: Option<Style>) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Subsup),
            style,
            ..Default::default()
        },
        AtomKind::Subsup,
    );
    tree.atom_mut(id).subsup_placement = Some(Limits::Auto);
    id
}

pub fn new_composition(tree: &mut Tree, value: &str, mode: Option<ParseMode>) -> AtomId {
    tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Composition),
            mode: Some(mode.unwrap_or(ParseMode::Math)),
            value: Some(value.into()),
            ..Default::default()
        },
        AtomKind::Composition,
    )
}

/// A raw LaTeX character (LaTeX editing mode).
pub fn new_latex(tree: &mut Tree, value: &str, is_suggestion: bool) -> AtomId {
    tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Latex),
            value: Some(value.into()),
            mode: Some(ParseMode::Latex),
            ..Default::default()
        },
        AtomKind::Latex {
            is_suggestion,
            is_error: false,
        },
    )
}

pub fn latex_json(tree: &Tree, id: AtomId) -> Value {
    let a = tree.atom(id);
    let mut m = Map::new();
    m.insert("type".into(), Value::String("latex".into()));
    if let Some(v) = &a.value {
        m.insert("value".into(), Value::String(v.clone()));
    }
    if let AtomKind::Latex {
        is_suggestion,
        is_error,
    } = a.kind
    {
        if is_suggestion {
            m.insert("isSuggestion".into(), Value::Bool(true));
        }
        if is_error {
            m.insert("isError".into(), Value::Bool(true));
        }
    }
    Value::Object(m)
}

/// A raw LaTeX editing zone: one LatexAtom per character.
pub fn new_latex_group(tree: &mut Tree, latex: &str) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::LatexGroup),
            mode: Some(ParseMode::Latex),
            ..Default::default()
        },
        AtomKind::LatexGroup {
            source_wrapper: false,
        },
    );
    let body: Vec<AtomId> = latex
        .chars()
        .map(|c| new_latex(tree, &c.to_string(), false))
        .collect();
    tree.set_children(id, Some(&body), BranchName::Body);
    tree.atom_mut(id).skip_boundary = true;
    id
}

/// Mark a LaTeX group as an editor's source wrapper: it is written as typed.
pub fn mark_source_wrapper(tree: &mut Tree, id: AtomId) {
    if let AtomKind::LatexGroup { source_wrapper } = &mut tree.atom_mut(id).kind {
        *source_wrapper = true;
    }
}

/// The base options a class constructor passes on from CreateAtomOptions.
#[derive(Clone, Debug, Default)]
pub struct CreateOptions {
    pub mode: Option<ParseMode>,
    pub command: Option<String>,
    pub style: Option<Style>,
    pub args: Option<crate::parse::types::Args>,
}

impl CreateOptions {
    fn into_atom(self, type_: AtomType) -> AtomOptions {
        AtomOptions {
            type_: Some(type_),
            mode: self.mode,
            command: self.command,
            style: self.style,
            args: self.args,
            ..Default::default()
        }
    }
}

/// An accent: a character (`accent_char`) or an SVG accent over the body.
pub fn new_accent(
    tree: &mut Tree,
    o: CreateOptions,
    accent_char: Option<u32>,
    svg_accent: Option<String>,
    body: Option<Vec<AtomId>>,
) -> AtomId {
    let mut ao = o.into_atom(AtomType::Accent);
    ao.body = body;
    let accent = accent_char.filter(|&c| c != 0);
    let svg = if accent.is_some() { None } else { svg_accent };
    let id = tree.new_atom_kind(
        ao,
        AtomKind::Accent {
            accent,
            svg_accent: svg,
        },
    );
    let a = tree.atom_mut(id);
    a.skip_boundary = true;
    a.capture_selection = true;
    id
}

pub fn accent_json(tree: &Tree, id: AtomId, mut result: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Accent { accent, svg_accent } = &tree.atom(id).kind {
        if let Some(a) = accent {
            result.insert("accentChar".into(), Value::from(*a));
        }
        if let Some(s) = svg_accent {
            result.insert("svgAccent".into(), Value::String(s.clone()));
        }
    }
    result
}

/// A square root (`index` the root's index, in the `above` branch).
pub fn new_surd(
    tree: &mut Tree,
    o: CreateOptions,
    body: Vec<AtomId>,
    index: Option<Vec<AtomId>>,
) -> AtomId {
    let mode = o.mode.unwrap_or(ParseMode::Math);
    let mut ao = o.into_atom(AtomType::Surd);
    ao.mode = Some(mode);
    ao.display_contains_highlight = Some(true);
    ao.body = Some(body);
    let id = tree.new_atom_kind(ao, AtomKind::Surd);
    tree.set_children(id, index.as_deref(), BranchName::Above);
    id
}

pub fn surd_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let command = tree.atom(id).command.clone();
    let body = body_to_latex(tree, id, options);
    if tree.branch(id, BranchName::Above).is_some() && !tree.has_empty_branch(id, BranchName::Above)
    {
        let above = crate::parse::serialize::branch_to_latex(tree, id, BranchName::Above, options);
        return crate::parse::tokenizer::latex_command(&format!("{command}[{above}]"), &[&body]);
    }
    if body.len() == 1 && body.as_bytes()[0].is_ascii_digit() {
        return format!("{command}{body}");
    }
    crate::parse::tokenizer::latex_command(&command, &[&body])
}

/// \phantom, \smash and friends.
#[derive(Clone, Copy, Debug, Default)]
pub struct PhantomFlags {
    pub is_invisible: bool,
    pub smash_height: bool,
    pub smash_depth: bool,
    pub smash_width: bool,
}

pub fn new_phantom(
    tree: &mut Tree,
    o: CreateOptions,
    body: Vec<AtomId>,
    f: PhantomFlags,
) -> AtomId {
    let mut ao = o.into_atom(AtomType::Phantom);
    ao.body = Some(body);
    let id = tree.new_atom_kind(
        ao,
        AtomKind::Phantom {
            is_invisible: f.is_invisible,
            smash_height: f.smash_height,
            smash_depth: f.smash_depth,
            smash_width: f.smash_width,
        },
    );
    tree.atom_mut(id).capture_selection = true;
    id
}

pub fn phantom_json(tree: &Tree, id: AtomId, mut result: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Phantom {
        is_invisible,
        smash_height,
        smash_depth,
        smash_width,
    } = tree.atom(id).kind
    {
        for (k, v) in [
            ("isInvisible", is_invisible),
            ("smashDepth", smash_depth),
            ("smashHeight", smash_height),
            ("smashWidth", smash_width),
        ] {
            if v {
                result.insert(k.into(), Value::Bool(true));
            }
        }
    }
    result
}

/// \llap, \rlap, \mathllap...: a body (a string becomes one atom) overlapping its neighbours.
pub fn new_overlap(
    tree: &mut Tree,
    o: CreateOptions,
    body: Result<Vec<AtomId>, String>,
    align: Option<String>,
    box_type: Option<String>,
) -> AtomId {
    let body = match body {
        Ok(b) => b,
        Err(s) => vec![tree.new_atom(AtomOptions {
            value: Some(s),
            ..Default::default()
        })],
    };
    let mut ao = o.into_atom(AtomType::Overlap);
    ao.body = Some(body);
    let id = tree.new_atom_kind(ao, AtomKind::Overlap { align, box_type });
    tree.atom_mut(id).skip_boundary = true;
    id
}

pub fn overlap_json(tree: &Tree, id: AtomId, mut result: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Overlap { align, box_type } = &tree.atom(id).kind {
        if let Some(a) = align.as_ref().filter(|a| !a.is_empty()) {
            result.insert("align".into(), Value::String(a.clone()));
        }
        if let Some(b) = box_type.as_ref().filter(|b| !b.is_empty()) {
            result.insert("boxType".into(), Value::String(b.clone()));
        }
    }
    result
}

/// \mathtip, \texttip: a body and a tooltip (its own root atom, `content` its mode).
pub fn new_tooltip(
    tree: &mut Tree,
    o: CreateOptions,
    content: ParseMode,
    body: Option<Vec<AtomId>>,
    tooltip: Option<Vec<AtomId>>,
) -> AtomId {
    let root = tree.new_atom(AtomOptions {
        type_: Some(AtomType::Root),
        mode: Some(content),
        body: tooltip,
        style: Some(Style::new()),
        ..Default::default()
    });
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Tooltip),
            command: o.command,
            mode: o.mode,
            style: o.style,
            body,
            display_contains_highlight: Some(true),
            ..Default::default()
        },
        AtomKind::Tooltip { tooltip: root },
    );
    let a = tree.atom_mut(id);
    a.skip_boundary = true;
    a.capture_selection = false;
    id
}

pub fn tooltip_json(tree: &Tree, id: AtomId, mut result: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Tooltip { tooltip } = tree.atom(id).kind {
        if let Some(body) = tree.branch(tooltip, BranchName::Body) {
            let atoms: Vec<Value> = body
                .iter()
                .filter(|&&x| !tree.is(x, AtomType::First))
                .map(|&x| tree.to_json(x))
                .collect();
            result.insert("tooltip".into(), Value::Array(atoms));
        }
    }
    result
}

/// A space: \quad, \, (no width) or \hspace, \kern (a width; `braced` if written in braces).
pub fn new_spacing(
    tree: &mut Tree,
    o: CreateOptions,
    width: Option<LatexValue>,
    braced: bool,
) -> AtomId {
    tree.new_atom_kind(
        o.into_atom(AtomType::Spacing),
        AtomKind::Spacing { width, braced },
    )
}

pub fn spacing_json(tree: &Tree, id: AtomId, mut result: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Spacing { width, braced } = &tree.atom(id).kind {
        if let Some(w) = width {
            result.insert("width".into(), w.to_json());
        }
        if *braced {
            result.insert("braced".into(), Value::Bool(true));
        }
    }
    result
}

pub fn spacing_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let a = tree.atom(id);
    if !options.expand_macro {
        if let Some(v) = &a.verbatim_latex {
            return v.clone();
        }
    }
    if let Some(s) = crate::parse::serialize::definition_serialize(tree, id, options) {
        return s;
    }
    let command = a.command.clone();
    let AtomKind::Spacing { width, braced } = &a.kind else {
        return command;
    };
    let Some(width) = width else { return command };
    let value = serialize_latex_value(Some(width)).unwrap_or_default();
    if *braced && !matches!(width.kind, ValueKind::Register { .. }) {
        return format!("{command}{{{value}}}");
    }
    format!("{command}{value}")
}

/// A JSON number for an index or size.
pub fn json_num(n: f64) -> Value {
    num(n)
}
