//! PlaceholderAtom (an empty slot) and PromptAtom (a named slot). Ported from ui/kernel/src/kernel/atoms/
//! placeholder.ts and prompt.ts.

use serde_json::{Map, Value};

use crate::parse::atom::{AtomId, AtomKind, AtomOptions, Tree};
use crate::parse::serialize::{body_to_latex, ToLatexOptions};
use crate::parse::tokenizer::latex_command;
use crate::parse::types::{AtomType, BranchName, ParseMode, Style};

pub fn new_placeholder(tree: &mut Tree, mode: Option<ParseMode>, style: Option<Style>) -> AtomId {
    tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Placeholder),
            command: Some("\\placeholder".into()),
            mode: Some(mode.unwrap_or(ParseMode::Math)),
            style,
            capture_selection: Some(true),
            ..Default::default()
        },
        AtomKind::Placeholder,
    )
}

pub fn placeholder_serialize(options: &ToLatexOptions) -> String {
    if options.skip_placeholders {
        String::new()
    } else {
        "\\placeholder{}".into()
    }
}

pub fn new_prompt(
    tree: &mut Tree,
    placeholder_id: Option<String>,
    correctness: Option<String>,
    locked: bool,
    body: Option<Vec<AtomId>>,
    mode: Option<ParseMode>,
    style: Option<Style>,
) -> AtomId {
    let id = tree.new_atom_kind(
        AtomOptions {
            type_: Some(AtomType::Prompt),
            mode: Some(mode.unwrap_or(ParseMode::Math)),
            style,
            command: Some("\\placeholder".into()),
            capture_selection: Some(locked),
            ..Default::default()
        },
        AtomKind::Prompt {
            placeholder_id,
            correctness,
            locked,
        },
    );
    tree.set_children(id, body.as_deref(), BranchName::Body);
    id
}

pub fn prompt_json(tree: &Tree, id: AtomId, mut result: Map<String, Value>) -> Map<String, Value> {
    if let AtomKind::Prompt {
        placeholder_id,
        correctness,
        locked,
    } = &tree.atom(id).kind
    {
        if let Some(p) = placeholder_id.as_ref().filter(|p| !p.is_empty()) {
            result.insert("placeholderId".into(), Value::String(p.clone()));
        }
        if let Some(c) = correctness.as_ref().filter(|c| !c.is_empty()) {
            result.insert("correctness".into(), Value::String(c.clone()));
        }
        result.insert("locked".into(), Value::Bool(*locked));
    }
    result
}

pub fn prompt_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let value = body_to_latex(tree, id, options);
    if options.skip_placeholders {
        return value;
    }
    let mut command = "\\placeholder".to_string();
    if let AtomKind::Prompt {
        placeholder_id,
        correctness,
        locked,
    } = &tree.atom(id).kind
    {
        if let Some(p) = placeholder_id.as_ref().filter(|p| !p.is_empty()) {
            command += &format!("[{p}]");
        }
        match correctness.as_deref() {
            Some("correct") => command += "[correct]",
            Some("incorrect") => command += "[incorrect]",
            _ => {}
        }
        if *locked {
            command += "[locked]";
        }
    }
    latex_command(&command, &[&value])
}
