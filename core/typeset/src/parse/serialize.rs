//! Atoms back to LaTeX (Mode.serialize, Atom._serialize and the class overrides). The parser needs it for the
//! displays of macro arguments and for \placeholder's default value. Ported from ui/kernel/src/kernel/core/
//! modes-utils.ts, modes-math.ts, modes-text.ts, modes-latex.ts and atom-class.ts.

use super::atom::{AtomId, AtomKind, Tree};
use super::atoms::{array, macro_atom, placeholder, simple, structures};
use super::js::len16;
use super::registry::{char_to_latex, get_definition, Definition};
use super::tokenizer::{join_latex, latex_command};
use super::types::{AtomType, BranchName, ParseMode, SVal};

/// The options of serialization (core/types.ts ToLatexOptions).
#[derive(Clone, Debug, PartialEq)]
pub struct ToLatexOptions {
    pub expand_macro: bool,
    pub skip_styles: bool,
    pub skip_placeholders: bool,
    /// 'text', 'math' or 'inline-math'
    pub default_mode: String,
}

impl ToLatexOptions {
    pub fn new(default_mode: &str) -> ToLatexOptions {
        ToLatexOptions {
            expand_macro: false,
            skip_styles: false,
            skip_placeholders: false,
            default_mode: default_mode.into(),
        }
    }
    pub fn with_mode(&self, mode: &str) -> ToLatexOptions {
        ToLatexOptions {
            default_mode: mode.into(),
            ..self.clone()
        }
    }
}

/// The verbatim LaTeX of an atom when the options allow it.
pub fn verbatim(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> Option<String> {
    if options.expand_macro || options.skip_styles || options.skip_placeholders {
        return None;
    }
    tree.atom(id).verbatim_latex.clone()
}

/// The serialization of the atom's command definition, if it has one.
pub fn definition_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> Option<String> {
    let a = tree.atom(id);
    match get_definition(&a.command, a.mode) {
        Some(Definition::Function { def, .. }) => {
            def.serialize.as_ref().map(|f| f(tree, id, options))
        }
        _ => None,
    }
}

/// Atom.serialize / Mode.serialize: a list of atoms as LaTeX.
pub fn serialize_atoms(tree: &Tree, atoms: &[AtomId], options: &ToLatexOptions) -> String {
    if atoms.is_empty() {
        return String::new();
    }
    if options.skip_styles {
        let mut body = Vec::new();
        for run in mode_runs(tree, atoms) {
            body.extend(serialize_mode_run(tree, &run, options));
        }
        return join_latex(&body);
    }
    join_latex(&emit_font_size_run(tree, atoms, options))
}

fn serialize_mode_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    match tree.atom(run[0]).mode {
        ParseMode::Math => math_serialize(tree, run, options),
        ParseMode::Text => text_serialize(tree, run, options),
        // an editor's source wrapper (a command group typed in the LaTeX box) is kept whole
        ParseMode::Latex => run
            .iter()
            .filter_map(|&x| match tree.atom(x).kind {
                AtomKind::Latex {
                    is_suggestion: false,
                    ..
                } => Some(tree.atom(x).value.clone().unwrap_or_default()),
                AtomKind::LatexGroup {
                    source_wrapper: true,
                } => Some(atom_serialize(tree, x, options)),
                _ => None,
            })
            .collect(),
    }
}

fn mode_runs(tree: &Tree, atoms: &[AtomId]) -> Vec<Vec<AtomId>> {
    let mut result = Vec::new();
    let mut run: Vec<AtomId> = Vec::new();
    let mut current: Option<ParseMode> = None;
    for &atom in atoms {
        if tree.is(atom, AtomType::First) {
            continue;
        }
        let mode = tree.atom(atom).mode;
        if Some(mode) != current {
            if !run.is_empty() {
                result.push(std::mem::take(&mut run));
            }
            run = vec![atom];
            current = Some(mode);
        } else {
            run.push(atom);
        }
    }
    if !run.is_empty() {
        result.push(run);
    }
    result
}

/// The bold weight of a math atom ('bold' or '').
fn weight_string(tree: &Tree, atom: Option<AtomId>) -> String {
    let Some(atom) = atom else {
        return String::new();
    };
    let a = tree.atom(atom);
    if a.mode != ParseMode::Math {
        return String::new();
    }
    match a.style.str("variantStyle") {
        Some("bold") | Some("bolditalic") => "bold".into(),
        _ => String::new(),
    }
}

/// The variant and variant style of an atom in one string.
fn variant_string(tree: &Tree, atom: Option<AtomId>) -> String {
    let Some(atom) = atom else {
        return String::new();
    };
    let style = &tree.atom(atom).style;
    let Some(variant) = style.str("variant") else {
        return "normal".into();
    };
    let mut result = variant.to_string();
    let plain = [
        "calligraphic",
        "fraktur",
        "double-struck",
        "script",
        "monospace",
        "sans-serif",
    ];
    if !plain.contains(&variant) && style.truthy("variantStyle") {
        result += "-";
        result += style.str("variantStyle").unwrap_or("");
    }
    result
}

fn is_basic_bold(tree: &Tree, atom: Option<AtomId>) -> bool {
    atom.is_some_and(|a| {
        let s = &tree.atom(a).style;
        s.str("variant") == Some("normal") && s.str("variantStyle") == Some("bold")
    })
}

/// Runs of atoms with the same value of a style property ('variant', 'bold', 'kernelBoldScope' or a style key).
fn property_runs(tree: &Tree, atoms: &[AtomId], property: &str) -> Vec<Vec<AtomId>> {
    let mut result = Vec::new();
    let mut run: Vec<AtomId> = Vec::new();
    let mut current = SVal::Undefined;
    for &atom in atoms {
        if tree.is(atom, AtomType::First) {
            continue;
        }
        let value = match property {
            "variant" => SVal::Str(variant_string(tree, Some(atom))),
            "bold" => SVal::Str(weight_string(tree, Some(atom))),
            "kernelBoldScope" => SVal::Str(format!(
                "{}:{}",
                weight_string(tree, Some(atom)),
                if is_basic_bold(tree, Some(atom)) {
                    "basic-font"
                } else {
                    "other"
                }
            )),
            key => tree
                .atom(atom)
                .style
                .get(key)
                .cloned()
                .unwrap_or(SVal::Undefined),
        };
        if value == current {
            run.push(atom);
        } else {
            if !run.is_empty() {
                result.push(std::mem::take(&mut run));
            }
            run = vec![atom];
            current = value;
        }
    }
    if !run.is_empty() {
        result.push(run);
    }
    result
}

fn parent_style_str(tree: &Tree, atom: AtomId, key: &str) -> (bool, Option<SVal>) {
    match tree.atom(atom).parent {
        Some(p) => (true, tree.atom(p).style.get(key).cloned()),
        None => (false, None),
    }
}

fn emit_color_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    let (has_parent, parent_color) = parent_style_str(tree, run[0], "color");
    let mut result = Vec::new();
    let mode = if options.default_mode == "text" {
        "text"
    } else {
        "math"
    };
    for color_run in property_runs(tree, run, "color") {
        let style = tree.atom(color_run[0]).style.clone();
        let mut body = Vec::new();
        for mode_run in mode_runs(tree, &color_run) {
            body.extend(serialize_mode_run(
                tree,
                &mode_run,
                &options.with_mode(mode),
            ));
        }
        let color = style.str("color").filter(|c| !c.is_empty());
        let differs = !has_parent || parent_color.as_ref().and_then(|c| c.as_str()) != color;
        if let (false, Some(color), true) = (options.skip_styles, color, differs) {
            if color != "none" {
                let c = style.str("verbatimColor").unwrap_or(color);
                let command = command_of(crate::commands::Structure::Color { argument: true });
                result.push(latex_command(&command, &[c, &join_latex(&body)]));
                continue;
            }
        }
        result.push(join_latex(&body));
    }
    result
}

fn emit_background_color_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    let (has_parent, parent_color) = parent_style_str(tree, run[0], "backgroundColor");
    property_runs(tree, run, "backgroundColor")
        .into_iter()
        .map(|x| {
            let style = tree.atom(x[0]).style.clone();
            if let Some(bg) = style
                .str("backgroundColor")
                .filter(|c| !c.is_empty() && *c != "none")
            {
                if !has_parent || parent_color.as_ref().and_then(|c| c.as_str()) != Some(bg) {
                    let c = style.str("verbatimBackgroundColor").unwrap_or(bg);
                    return latex_command(
                        &command_of(crate::commands::Structure::ColorBox),
                        &[
                            c,
                            &join_latex(&emit_color_run(tree, &x, &options.with_mode("text"))),
                        ],
                    );
                }
            }
            join_latex(&emit_color_run(tree, &x, options))
        })
        .collect()
}

/// The size commands by size (1 `\tiny` to 10 `\Huge`), from the table's size entries; "" for none.
fn size_commands() -> &'static [String] {
    static SIZES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    SIZES.get_or_init(|| {
        (0..=10)
            .map(
                |n| match crate::commands::name_of(crate::commands::Structure::Size(n)) {
                    "" => String::new(),
                    name => format!("\\{name}"),
                },
            )
            .collect()
    })
}

fn size_command(v: Option<&SVal>) -> Option<&'static str> {
    let n = match v? {
        SVal::Num(n) => *n,
        SVal::Str(s) => super::js::to_number(s),
        SVal::Undefined | SVal::Null => return None,
    };
    let sizes = size_commands();
    if n >= 0.0 && n.fract() == 0.0 && (n as usize) < sizes.len() {
        Some(sizes[n as usize].as_str())
    } else {
        None
    }
}

fn emit_font_size_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    if run.is_empty() {
        return Vec::new();
    }
    let (has_parent, context_size) = parent_style_str(tree, run[0], "fontSize");
    let mut result = Vec::new();
    for size_run in property_runs(tree, run, "fontSize") {
        let fontsize = tree.atom(size_run[0]).style.get("fontSize").cloned();
        let body = emit_background_color_run(tree, &size_run, options);
        let set = fontsize
            .as_ref()
            .is_some_and(|f| f.truthy() && f.as_str() != Some("auto"));
        if set && (!has_parent || context_size != fontsize) {
            result.push(size_command(fontsize.as_ref()).unwrap_or("").to_string());
        }
        result.extend(body);
    }
    result
}

fn math_serialize(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    let result = emit_bold_run(tree, run, &options.with_mode("math"));
    if result.is_empty() || options.default_mode != "text" {
        return result;
    }
    let mut out = vec!["$ ".to_string()];
    out.extend(result);
    out.push(" $".into());
    out
}

fn emit_bold_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    property_runs(tree, run, "kernelBoldScope")
        .into_iter()
        .map(|x| {
            let first = Some(x[0]);
            let weight = weight_string(tree, first);
            let variant = variant_string(tree, first);
            if weight != "bold" || variant.ends_with("-bolditalic") {
                return join_latex(&emit_variant_run(tree, &x, options));
            }
            let parent = tree.atom(x[0]).parent;
            if weight_string(tree, parent) == "bold"
                && is_basic_bold(tree, first) == is_basic_bold(tree, parent)
            {
                return join_latex(&emit_variant_run(tree, &x, options));
            }
            let inner = join_latex(&emit_variant_run(tree, &x, options));
            if is_basic_bold(tree, first) {
                let bold = crate::commands::alphabet_of(crate::commands::kinds::Family::Bf)
                    .map_or("", crate::commands::recorded_name);
                latex_command(bold, &[&inner])
            } else {
                let bold = command_of(crate::commands::Structure::Bold { written: true });
                latex_command(&bold, &[&inner])
            }
        })
        .collect()
}

/// The math alphabet command written for a variant string (the alphabet entry that names it), "" for none.
fn variant_command(variant: &str) -> &'static str {
    crate::commands::alphabet_written(variant).map_or("", crate::commands::recorded_name)
}

/// The variant string an alphabet is written back for: the variant, and for variants that are no alphabet of
/// their own (normal, main, ams) its variant style after a `-` (`normal-up`).
pub fn alphabet_key(variant: &str, variant_style: Option<&str>) -> String {
    let plain = [
        "calligraphic",
        "fraktur",
        "double-struck",
        "script",
        "monospace",
        "sans-serif",
    ];
    match variant_style.filter(|s| !s.is_empty()) {
        Some(vs) if !plain.contains(&variant) => format!("{variant}-{vs}"),
        _ => variant.to_string(),
    }
}

/// The command of a structure kind, with its backslash.
fn command_of(kind: crate::commands::Structure) -> String {
    format!("\\{}", crate::commands::name_of(kind))
}

fn emit_variant_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    let context_variant = variant_string(tree, tree.atom(run[0]).parent);
    property_runs(tree, run, "variant")
        .into_iter()
        .map(|x| {
            let variant = variant_string(tree, Some(x[0]));
            let mut command = "";
            if !variant.is_empty() && variant != context_variant {
                command = variant_command(&variant);
            }
            let last = *x.last().expect("run");
            let has_trailing = !command.is_empty()
                && (tree.branch(last, BranchName::Subscript).is_some()
                    || tree.branch(last, BranchName::Superscript).is_some());
            let trailing = if has_trailing {
                supsub_to_latex(tree, last, options)
            } else {
                String::new()
            };
            let parts: Vec<String> = x
                .iter()
                .enumerate()
                .map(|(index, &atom)| {
                    if has_trailing && index == x.len() - 1 {
                        if let Some(s) = definition_serialize(tree, atom, options) {
                            return s;
                        }
                        let a = tree.atom(atom);
                        let has_body = tree.branch(atom, BranchName::Body).is_some();
                        if has_body && !a.command.is_empty() {
                            return latex_command(
                                &a.command,
                                &[&body_to_latex(tree, atom, options)],
                            );
                        }
                        if has_body {
                            return body_to_latex(tree, atom, options);
                        }
                        match a.value.as_deref() {
                            None | Some("") | Some("\u{200b}") => return String::new(),
                            Some(v) => {
                                return if a.command.is_empty() {
                                    v.to_string()
                                } else {
                                    a.command.clone()
                                }
                            }
                        }
                    }
                    atom_serialize(tree, atom, options)
                })
                .collect();
            let arg = join_latex(&parts);
            if command.is_empty() {
                arg
            } else {
                latex_command(command, &[&arg]) + &trailing
            }
        })
        .collect()
}

fn text_serialize(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    let mut needs_wrap = options.default_mode != "text";
    let options = options.with_mode("text");
    property_runs(tree, run, "fontFamily")
        .into_iter()
        .map(|x| {
            needs_wrap = needs_wrap
                && !x.iter().all(|&a| {
                    let s = &tree.atom(a).style;
                    s.truthy("fontFamily")
                        || s.truthy("fontShape")
                        || s.truthy("fontSeries")
                        || s.truthy("fontSize")
                });
            let s = join_latex(&emit_size_text_run(tree, &x, &options));
            let family = tree.atom(x[0]).style.str("fontFamily").map(str::to_string);
            let command = match family.as_deref() {
                Some("roman") => "textrm",
                Some("monospace") => "texttt",
                Some("sans-serif") => "textsf",
                _ => "",
            };
            if !command.is_empty() {
                return format!("\\{command}{{{s}}}");
            }
            if let Some(f) = family.filter(|f| !f.is_empty()) {
                return format!("{{\\fontfamily{{{f}}} {s}}}");
            }
            if needs_wrap {
                return format!("\\text{{{s}}}");
            }
            s
        })
        .collect()
}

fn emit_size_text_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    property_runs(tree, run, "fontSize")
        .into_iter()
        .map(|x| {
            let s = join_latex(&emit_series_text_run(tree, &x, options));
            match size_command(tree.atom(x[0]).style.get("fontSize")).filter(|c| !c.is_empty()) {
                Some(c) => format!("{c} {s}"),
                None => s,
            }
        })
        .collect()
}

fn emit_series_text_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    property_runs(tree, run, "fontSeries")
        .into_iter()
        .map(|x| {
            let s = join_latex(&emit_shape_text_run(tree, &x, options));
            let series = tree
                .atom(x[0])
                .style
                .str("fontSeries")
                .unwrap_or("")
                .to_string();
            let command = match series.as_str() {
                "b" => "\\textbf",
                "l" => "\\textlf",
                "m" => "\\textmd",
                _ => "",
            };
            if !series.is_empty() && command.is_empty() {
                return format!("{{{}{s}}}", latex_command("\\fontseries", &[&series]));
            }
            if command.is_empty() {
                s
            } else {
                latex_command(command, &[&s])
            }
        })
        .collect()
}

fn emit_shape_text_run(tree: &Tree, run: &[AtomId], options: &ToLatexOptions) -> Vec<String> {
    property_runs(tree, run, "fontShape")
        .into_iter()
        .map(|x| {
            let parts: Vec<String> = x
                .iter()
                .map(|&a| atom_serialize(tree, a, options))
                .collect();
            let s = join_latex(&parts);
            let shape = tree
                .atom(x[0])
                .style
                .str("fontShape")
                .unwrap_or("")
                .to_string();
            let command = match shape.as_str() {
                "it" => "\\textit",
                "sl" => "\\textsl",
                "sc" => "\\textsc",
                "n" => "\\textup",
                _ => "",
            };
            if command.is_empty() && !shape.is_empty() {
                return format!("{{{}{s}}}", latex_command("\\fontshape", &[&shape]));
            }
            if command.is_empty() {
                s
            } else {
                latex_command(command, &[&s])
            }
        })
        .collect()
}

/// Atom.bodyToLatex
pub fn body_to_latex(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let body = tree
        .branch(id, BranchName::Body)
        .cloned()
        .unwrap_or_default();
    serialize_atoms(tree, &body, options)
}

/// The LaTeX of a named branch (aboveToLatex, belowToLatex).
pub fn branch_to_latex(
    tree: &Tree,
    id: AtomId,
    name: BranchName,
    options: &ToLatexOptions,
) -> String {
    let atoms = tree.branch(id, name).cloned().unwrap_or_default();
    serialize_atoms(tree, &atoms, options)
}

/// Atom.supsubToLatex
pub fn supsub_to_latex(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let mut result = String::new();
    let options = options.with_mode("math");
    if let Some(sub) = tree.branch(id, BranchName::Subscript) {
        let sub = serialize_atoms(tree, sub, &options);
        let n = len16(&sub);
        if n == 0 {
            result += "_{}";
        } else if n == 1 && sub.as_bytes()[0].is_ascii_digit() {
            result += &format!("_{sub}");
        } else {
            result += &format!("_{{{sub}}}");
        }
    }
    if let Some(sup) = tree.branch(id, BranchName::Superscript) {
        let sup = serialize_atoms(tree, sup, &options);
        let n = len16(&sup);
        if n == 0 {
            result += "^{}";
        } else if n == 1 {
            if sup == "\u{2032}" {
                result += "^\\prime ";
            } else if sup == "\u{2033}" {
                result += "^\\doubleprime ";
            } else if sup.as_bytes()[0].is_ascii_digit() {
                result += &format!("^{sup}");
            } else {
                result += &format!("^{{{sup}}}");
            }
        } else {
            result += &format!("^{{{sup}}}");
        }
    }
    result
}

/// Atom._serialize of the Atom class.
pub fn base_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    if let Some(v) = verbatim(tree, id, options) {
        return v;
    }
    if let Some(s) = definition_serialize(tree, id, options) {
        return s;
    }
    let a = tree.atom(id);
    let has_body = tree.branch(id, BranchName::Body).is_some();
    if has_body && !a.command.is_empty() {
        return join_latex(&[
            latex_command(&a.command, &[&body_to_latex(tree, id, options)]),
            supsub_to_latex(tree, id, options),
        ]);
    }
    if has_body {
        return join_latex(&[
            body_to_latex(tree, id, options),
            supsub_to_latex(tree, id, options),
        ]);
    }
    match a.value.as_deref() {
        None | Some("") | Some("\u{200b}") => String::new(),
        _ => a.command.clone(),
    }
}

/// Atom._serialize with the overrides of the atom classes.
pub fn atom_serialize(tree: &Tree, id: AtomId, options: &ToLatexOptions) -> String {
    let a = tree.atom(id);
    match &a.kind {
        AtomKind::Array(_) => array::array_serialize(tree, id, options),
        AtomKind::Box(_) => {
            if !options.skip_styles {
                base_serialize(tree, id, options)
            } else {
                join_latex(&[
                    body_to_latex(tree, id, options),
                    supsub_to_latex(tree, id, options),
                ])
            }
        }
        AtomKind::Chem { .. } => a.verbatim_latex.clone().unwrap_or_default(),
        AtomKind::Composition => String::new(),
        AtomKind::MiddleDelim { .. } | AtomKind::SizedDelim { .. } => {
            structures::delim_serialize(tree, id, options)
        }
        AtomKind::Enclose(_) => structures::enclose_serialize(tree, id, options),
        AtomKind::ExtensibleSymbol { .. } | AtomKind::Operator { .. } => {
            structures::operator_serialize(tree, id, options)
        }
        AtomKind::Group => {
            if let Some(v) = verbatim(tree, id, options) {
                return v;
            }
            if let Some(s) = definition_serialize(tree, id, options) {
                return s;
            }
            format!("{{{}}}", body_to_latex(tree, id, options))
        }
        AtomKind::LatexGroup { .. } => tree
            .branch(id, BranchName::Body)
            .map(|b| {
                b.iter()
                    .map(|&x| tree.atom(x).value.clone().unwrap_or_default())
                    .collect()
            })
            .unwrap_or_default(),
        AtomKind::LeftRight { .. } => structures::leftright_serialize(tree, id, options),
        AtomKind::Macro(m) => {
            if m.defined_serialize {
                if let Some(s) = definition_serialize(tree, id, options) {
                    return s;
                }
            }
            macro_atom::macro_serialize(tree, id, options)
        }
        AtomKind::MacroArgument { .. } => body_to_latex(tree, id, options),
        AtomKind::Placeholder => placeholder::placeholder_serialize(options),
        AtomKind::Prompt { .. } => placeholder::prompt_serialize(tree, id, options),
        AtomKind::Spacing { .. } => simple::spacing_serialize(tree, id, options),
        AtomKind::Subsup => supsub_to_latex(tree, id, options),
        AtomKind::Surd => {
            if let Some(v) = verbatim(tree, id, options) {
                return v;
            }
            if let Some(s) = definition_serialize(tree, id, options) {
                return s;
            }
            simple::surd_serialize(tree, id, options)
        }
        AtomKind::Text => match &a.verbatim_latex {
            Some(v) => v.clone(),
            None => {
                let cp = a
                    .value
                    .as_deref()
                    .and_then(|v| v.chars().next())
                    .map(|c| c as u32);
                char_to_latex(ParseMode::Text, cp)
            }
        },
        _ => base_serialize(tree, id, options),
    }
}
