//! MacroAtom (a macro and its expansion; package commands with a source template) and MacroArgumentAtom (an
//! argument slot inside an unexpanded macro's expansion). Ported from ui/kernel/src/kernel/atoms/macro.ts.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::parse::atom::{AtomId, AtomKind, AtomOptions, MacroData, TemplatePart, Tree};
use crate::parse::js::num;
use crate::parse::serialize::{body_to_latex, ToLatexOptions};
use crate::parse::types::{AtomType, BranchName, ParseMode, Style};

/// The options of the MacroAtom constructor.
#[derive(Clone, Debug, Default)]
pub struct MacroOptions {
    pub expand: Option<bool>,
    pub args: Option<String>,
    pub argument_count: Option<usize>,
    pub argument_template: Option<Vec<TemplatePart>>,
    pub argument_sources: Option<Vec<String>>,
    pub argument_kinds: Option<Vec<String>>,
    pub argument_displays: Option<Vec<String>>,
    pub body: Vec<AtomId>,
    pub capture_selection: Option<bool>,
    pub style: Style,
}

fn math() -> ToLatexOptions {
    ToLatexOptions::new("math")
}

pub fn new_macro(tree: &mut Tree, command: &str, o: MacroOptions) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Macro),
            command: Some(command.into()),
            style: Some(o.style),
            ..Default::default()
        },
        AtomKind::Macro(Box::default()),
    );
    tree.set_children(id, Some(&o.body), BranchName::Body);
    let capture = match o.capture_selection {
        None => o.args.as_ref().is_none_or(|a| a.is_empty()),
        Some(c) => c,
    };
    tree.atom_mut(id).capture_selection = capture;
    let argument_count = o.argument_count.unwrap_or(0);
    let mut data = MacroData {
        macro_args: o.args,
        argument_count,
        expand: o.expand.unwrap_or(false),
        ..Default::default()
    };
    if let Some(template) = o.argument_template {
        let sources = o.argument_sources.unwrap_or_default();
        let displays = o.argument_displays.unwrap_or_else(|| {
            let slots = argument_slots(tree, id);
            (0..sources.len())
                .map(|i| {
                    slots
                        .get(&(i + 1))
                        .map(|&s| body_to_latex(tree, s, &math()))
                        .unwrap_or_default()
                })
                .collect()
        });
        data.argument_template = Some(template);
        data.argument_sources = Some(sources);
        data.argument_kinds = Some(o.argument_kinds.unwrap_or_default());
        data.argument_displays = Some(displays);
    } else if argument_count > 0 {
        data.argument_displays = Some(
            o.argument_displays
                .unwrap_or_else(|| slot_displays(tree, id, argument_count)),
        );
    }
    if let AtomKind::Macro(m) = &mut tree.atom_mut(id).kind {
        **m = data;
    }
    id
}

fn macro_data(tree: &Tree, id: AtomId) -> Option<&MacroData> {
    match &tree.atom(id).kind {
        AtomKind::Macro(m) => Some(m),
        _ => None,
    }
}

/// What each of the macro's slots holds now.
fn slot_displays(tree: &Tree, id: AtomId, count: usize) -> Vec<String> {
    let slots = argument_slots(tree, id);
    (0..count)
        .map(|i| {
            slots
                .get(&(i + 1))
                .map(|&s| body_to_latex(tree, s, &math()))
                .unwrap_or_default()
        })
        .collect()
}

/// The macro's own argument slots by number (the first of each), not those of a macro nested in an argument.
pub fn argument_slots(tree: &Tree, id: AtomId) -> BTreeMap<usize, AtomId> {
    let mut slots = BTreeMap::new();
    for child in tree.children(id) {
        let AtomKind::MacroArgument { argument_index } = tree.atom(child).kind else {
            continue;
        };
        if argument_index.fract() != 0.0 || !argument_index.is_finite() || argument_index < 0.0 {
            continue;
        }
        let index = argument_index as usize;
        if slots.contains_key(&index) {
            continue;
        }
        let mut owner = tree.atom(child).parent;
        while let Some(o) = owner {
            if tree.is(o, AtomType::Macro) {
                break;
            }
            owner = tree.atom(o).parent;
        }
        if owner == Some(id) {
            slots.insert(index, child);
        }
    }
    slots
}

pub fn macro_json(tree: &Tree, id: AtomId, mut m: Map<String, Value>) -> Map<String, Value> {
    let a = tree.atom(id);
    let Some(d) = macro_data(tree, id) else {
        return m;
    };
    if d.expand {
        m.insert("expand".into(), Value::Bool(true));
    }
    m.insert("captureSelection".into(), Value::Bool(a.capture_selection));
    if let Some(args) = d.macro_args.as_ref().filter(|s| !s.is_empty()) {
        m.insert("args".into(), Value::String(args.clone()));
    }
    if d.argument_count != 0 {
        m.insert("argumentCount".into(), Value::from(d.argument_count as u64));
    }
    if let Some(t) = &d.argument_template {
        let parts = t
            .iter()
            .map(|p| match p {
                TemplatePart::Text(s) => Value::String(s.clone()),
                TemplatePart::Arg(n) => Value::from(*n as u64),
            })
            .collect();
        m.insert("argumentTemplate".into(), Value::Array(parts));
        let strings = |v: &Option<Vec<String>>| {
            Value::Array(v.iter().flatten().cloned().map(Value::String).collect())
        };
        m.insert("argumentSources".into(), strings(&d.argument_sources));
        m.insert("argumentKinds".into(), strings(&d.argument_kinds));
    }
    if let Some(ds) = &d.argument_displays {
        m.insert(
            "argumentDisplays".into(),
            Value::Array(ds.iter().cloned().map(Value::String).collect()),
        );
    }
    m
}

/// A command name and what follows it: a space ends the name before a letter or digit.
fn join_command(command: &str, rest: &str) -> String {
    if crate::parse::tokenizer::ends_with_plain_command(command)
        && rest
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric())
    {
        format!("{command} {rest}")
    } else {
        format!("{command}{rest}")
    }
}

/// A writer of an edited package-command argument back into its source, by argument kind (registered by the
/// package commands); none: the slot's LaTeX.
pub type ArgumentWriter = fn(latex: &str, kind: &str) -> String;

pub fn macro_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let a = tree.atom(id);
    let Some(d) = macro_data(tree, id) else {
        return String::new();
    };
    if options.expand_macro && d.expand {
        return body_to_latex(tree, id, options);
    }
    if d.argument_template.is_some() {
        return package_source(tree, id, d, options);
    }
    if d.argument_count > 0 {
        let slots = argument_slots(tree, id);
        if (1..=d.argument_count).all(|i| slots.contains_key(&i)) {
            let displays = slot_displays(tree, id, d.argument_count);
            if d.macro_args.as_ref().is_some_and(|s| !s.is_empty())
                && d.argument_displays.as_ref().is_some_and(|ds| {
                    ds.iter()
                        .enumerate()
                        .all(|(i, l)| displays.get(i) == Some(l))
                })
            {
                return join_command(&a.command, d.macro_args.as_deref().unwrap_or(""));
            }
            let mut out = a.command.clone();
            for i in 1..=d.argument_count {
                out += &format!("{{{}}}", body_to_latex(tree, slots[&i], options));
            }
            return out;
        }
    }
    join_command(&a.command, d.macro_args.as_deref().unwrap_or(""))
}

fn package_source(tree: &Tree, id: AtomId, d: &MacroData, options: &ToLatexOptions) -> String {
    let slots = argument_slots(tree, id);
    let mut result = tree.atom(id).command.clone();
    for part in d.argument_template.iter().flatten() {
        let text = match part {
            TemplatePart::Text(s) => s.clone(),
            TemplatePart::Arg(n) => {
                let source = d
                    .argument_sources
                    .as_ref()
                    .and_then(|s| s.get(n - 1))
                    .cloned()
                    .unwrap_or_default();
                let kind = d
                    .argument_kinds
                    .as_ref()
                    .and_then(|s| s.get(n - 1))
                    .cloned()
                    .unwrap_or_default();
                match slots.get(n) {
                    None => source,
                    Some(&slot) => {
                        let latex = body_to_latex(tree, slot, &math());
                        if d.argument_displays.as_ref().and_then(|ds| ds.get(n - 1)) == Some(&latex)
                        {
                            source
                        } else {
                            let base_kind = kind.split(':').next().unwrap_or("");
                            let written = crate::parse::registry::registry()
                                .argument_writer(base_kind)
                                .map_or_else(
                                    || body_to_latex(tree, slot, options),
                                    |w| w(&body_to_latex(tree, slot, options), &kind),
                                );
                            if kind == "bare" && !is_single_token(&written) {
                                format!("{{{written}}}")
                            } else {
                                written
                            }
                        }
                    }
                }
            }
        };
        if crate::parse::tokenizer::ends_with_plain_command(&result)
            && text.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
        {
            result.push(' ');
        }
        result += &text;
    }
    result
}

/// `^(?:\\[a-zA-Z]+|\\.|[^\\{}\s])$`
fn is_single_token(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some('\\') => {
            let rest: Vec<char> = chars.collect();
            rest.len() == 1 || (!rest.is_empty() && rest.iter().all(|c| c.is_ascii_alphabetic()))
        }
        Some(c) => chars.next().is_none() && !matches!(c, '{' | '}') && !c.is_whitespace(),
        None => false,
    }
}

/// An argument slot of an unexpanded macro.
pub fn new_macro_argument(
    tree: &mut Tree,
    argument_index: f64,
    body: Vec<AtomId>,
    mode: Option<ParseMode>,
    style: Option<Style>,
) -> AtomId {
    let index = if argument_index.is_nan() {
        0.0
    } else {
        argument_index
    };
    tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::MacroArgument),
            mode: Some(mode.unwrap_or(ParseMode::Math)),
            style,
            body: Some(body),
            ..Default::default()
        },
        AtomKind::MacroArgument {
            argument_index: index,
        },
    )
}

pub fn macro_argument_json(
    tree: &Tree,
    id: AtomId,
    mut m: Map<String, Value>,
) -> Map<String, Value> {
    if let AtomKind::MacroArgument { argument_index } = tree.atom(id).kind {
        if argument_index != 0.0 {
            m.insert("argumentIndex".into(), num(argument_index));
        }
    }
    m
}
