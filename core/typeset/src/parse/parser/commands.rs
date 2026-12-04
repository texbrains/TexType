//! A symbol, literal or command with its arguments; the commands the parser reads itself (the placeholder,
//! length settings and macro definitions of the table). Ported from ui/kernel/src/kernel/core/parser.ts
//! (scanSymbolOrCommand, scanSymbolCommandOrLiteral).

use super::{is_literal, Parser};
use crate::commands::{structure_of, Structure};
use crate::parse::atom::{arg_atoms, AtomId, AtomOptions};
use crate::parse::atoms::{new_error, new_placeholder, new_prompt, new_text};
use crate::parse::modes::create_atom;
use crate::parse::registry::{get_definition, CreateAtomOptions, Definition};
use crate::parse::serialize::{serialize_atoms, ToLatexOptions};
use crate::parse::tokenizer::join_latex;
use crate::parse::types::{Argument, AtomType, ParseMode, RegisterValue};

fn from_cp(cp: u32) -> String {
    char::from_u32(cp).map(String::from).unwrap_or_default()
}

impl Parser {
    fn invisible_text(&mut self, verbatim: String) -> Vec<AtomId> {
        vec![self.tree.new_atom(AtomOptions {
            type_: Some(AtomType::Text),
            value: Some(String::new()),
            verbatim_latex: Some(verbatim),
            ..Default::default()
        })]
    }

    fn scan_placeholder_command(&mut self) -> Vec<AtomId> {
        let id = self.scan_optional_argument("string");
        let default_value = self.scan_optional_argument("math");
        let default_atoms = match &default_value {
            Some(Argument::Atoms(a)) => a.clone(),
            _ => Vec::new(),
        };
        let default_string =
            serialize_atoms(&self.tree, &default_atoms, &ToLatexOptions::new("math"));
        let mut correctness = None;
        let mut fallback = Vec::new();
        if default_string == "correct" {
            correctness = Some("correct".to_string());
        } else if default_string == "incorrect" {
            correctness = Some("incorrect".to_string());
        } else if !default_string.is_empty() {
            fallback = default_atoms;
        }
        let locked = matches!(self.scan_optional_argument("string"), Some(Argument::String(s)) if s == "locked");
        let value = self.scan_argument("auto");
        let body = match value {
            Some(Argument::Atoms(a)) if !a.is_empty() => a,
            Some(Argument::Group(g)) => g,
            _ => fallback,
        };
        let mode = self.parse_mode();
        let style = self.style();
        if let Some(Argument::String(id)) = id.filter(|a| a.as_str().is_some_and(|s| !s.is_empty()))
        {
            return vec![new_prompt(
                &mut self.tree,
                Some(id),
                correctness,
                locked,
                Some(body),
                Some(mode),
                Some(style),
            )];
        }
        vec![new_placeholder(&mut self.tree, Some(mode), Some(style))]
    }

    /// A symbol, or a command and its arguments: the atoms it makes (empty: nothing, None: no atom).
    pub fn scan_symbol_or_command(&mut self, command: &str) -> Option<Vec<AtomId>> {
        let mut command = command.to_string();
        let structure = command.strip_prefix('\\').and_then(structure_of);
        if let Some(Structure::Placeholder) = structure {
            return Some(self.scan_placeholder_command());
        }

        // array parameters set before an array: kept as written, an invisible atom
        let lengths: &[&str] = match structure {
            Some(Structure::LengthSetting { lengths } | Structure::MacroDefinition { lengths }) => {
                lengths
            }
            _ => &[],
        };
        if !lengths.is_empty() {
            let index = self.index;
            self.skip_whitespace();
            let register = if self.peek() == Some("<{>") {
                self.scan_literal_group()
            } else {
                self.get()
            };
            if lengths.contains(&register.as_str()) {
                self.skip_whitespace();
                if self.peek() == Some("<{>") {
                    self.scan_literal_group();
                    let verbatim = join_latex(&[command.clone(), self.source_from(index)]);
                    return Some(self.invisible_text(verbatim));
                }
            }
            self.index = index;
        }

        if let Some(Structure::MacroDefinition { .. }) = structure {
            let index = self.index;
            // the name in braces, or as one token (`\renewcommand\arraystretch{2}`, as LaTeX reads it)
            self.skip_whitespace();
            let cmd = if self.peek().is_some_and(|t| t.starts_with('\\')) {
                self.get()
            } else {
                self.scan_literal_group()
            };
            if cmd.is_empty() {
                // (the original reads `next()`, which returns nothing)
                self.next();
                return None;
            }
            let name: String = cmd.chars().skip(1).collect();
            if self.context.has_register(&name) {
                if let Some(Argument::String(value)) = self.scan_argument("string") {
                    self.context
                        .set_register(&name, Some(RegisterValue::String(value)));
                }
                let verbatim = join_latex(&[command.clone(), self.source_from(index)]);
                return Some(self.invisible_text(verbatim));
            }
        }

        if self.inline_in_place(&command) {
            return Some(Vec::new());
        }
        if let Some(m) = self.scan_macro(&command) {
            return Some(vec![m]);
        }

        let mode = self.parse_mode();
        let Some(info) = get_definition(&command, mode) else {
            if mode == ParseMode::Text {
                if self
                    .peek()
                    .is_some_and(|t| t.chars().any(|c| c.is_ascii_alphabetic()))
                {
                    command.push(' ');
                }
                let style = self.style();
                return Some(
                    command
                        .chars()
                        .map(|c| {
                            self.tree.new_atom(AtomOptions {
                                type_: Some(AtomType::Text),
                                value: Some(c.to_string()),
                                mode: Some(ParseMode::Text),
                                style: Some(style.clone()),
                                ..Default::default()
                            })
                        })
                        .collect(),
                );
            }
            self.on_error("unknown-command", Some(&command));
            return Some(vec![new_error(&mut self.tree, &command)]);
        };

        let initial = self.index;
        let result: Option<AtomId> = match info {
            Definition::Symbol { def, .. } => {
                let mut style = self.style();
                if let Some(v) = def.variant {
                    style.set_str("variant", v);
                }
                Some(self.tree.new_atom(AtomOptions {
                    type_: Some(def.type_),
                    command: Some(command.clone()),
                    style: Some(style),
                    value: Some(from_cp(def.codepoint)),
                    mode: Some(mode),
                    ..Default::default()
                }))
            }
            Definition::Bare { command: c } => {
                let style = self.style();
                Some(self.tree.new_atom(AtomOptions {
                    type_: Some(AtomType::Mord),
                    command: Some(c),
                    style: Some(style),
                    value: Some(command.clone()),
                    mode: Some(mode),
                    ..Default::default()
                }))
            }
            Definition::Function {
                def,
                command: info_command,
            } => {
                if def
                    .if_mode
                    .is_some_and(|m| !m.as_str().contains(mode.as_str()))
                {
                    // not applicable in this mode: ignored (TeX)
                    return Some(Vec::new());
                }
                let saved_mode = self.parse_mode();
                if let Some(m) = def.apply_mode {
                    self.set_parse_mode(m);
                }
                let (deferred, args) = match &def.parse {
                    Some(parse) => (None, parse(self)),
                    None => self.scan_arguments(&def.params, def.infix),
                };
                self.set_parse_mode(saved_mode);
                if def.apply_mode.is_some()
                    && def.apply_style.is_none()
                    && def.create_atom.is_none()
                {
                    let atoms = arg_atoms(args.first().and_then(Option::as_ref));
                    self.tree.mark_argument(&atoms);
                    return Some(atoms);
                }
                if def.infix {
                    self.on_error("too-many-infix-commands", Some(&command));
                    return None;
                }
                if let Some(create) = &def.create_atom {
                    let style = self.style();
                    let mode = self.parse_mode();
                    let atom = create(
                        self,
                        CreateAtomOptions {
                            command: command.clone(),
                            args,
                            style,
                            mode,
                        },
                    );
                    if let Some(d) = deferred {
                        let arg = self.scan_argument(&d);
                        let body = arg_atoms(arg.as_ref());
                        self.tree.set_children(
                            atom,
                            Some(&body),
                            crate::parse::types::BranchName::Body,
                        );
                    }
                    Some(atom)
                } else if let Some(apply) = &def.apply_style {
                    let current = self.style();
                    let style = apply(&current, &command, &args, &self.context);
                    let saved_mode = self.parse_mode();
                    if let Some(m) = def.apply_mode {
                        self.set_parse_mode(m);
                    }
                    if let Some(d) = deferred {
                        let save_style = self.style();
                        self.set_style(style);
                        let atoms = self.scan_argument(&d);
                        self.set_style(save_style);
                        self.set_parse_mode(saved_mode);
                        let result = arg_atoms(atoms.as_ref());
                        self.tree.mark_argument(&result);
                        return Some(match &def.apply_style_to_argument {
                            Some(f) => f(&mut self.tree, result),
                            None => result,
                        });
                    }
                    self.set_style(style);
                    None
                } else {
                    let style = self.style();
                    let mode = def.apply_mode.unwrap_or(self.parse_mode());
                    Some(self.tree.new_atom(AtomOptions {
                        type_: Some(AtomType::Mord),
                        command: Some(info_command.unwrap_or_else(|| command.clone())),
                        style: Some(style),
                        value: Some(command.clone()),
                        mode: Some(mode),
                        ..Default::default()
                    }))
                }
            }
        };
        let result = result?;
        // the atom keeps the command's source, unless its kind says not (\llap, \class)
        let verbatim = structure.is_none_or(Structure::verbatim);
        if self.tree.atom(result).verbatim_latex.is_none() && verbatim {
            let verbatim = join_latex(&[command.clone(), self.source_from(initial)]);
            if !verbatim.is_empty() {
                self.tree.atom_mut(result).verbatim_latex = Some(verbatim);
            }
        }
        if self.tree.atom(result).is_function && self.smart_fence {
            if let Some(fence) = self.scan_smart_fence() {
                return Some(vec![result, fence]);
            }
        }
        Some(vec![result])
    }

    /// The next token's atoms: a literal, a command, or a space in text mode.
    pub fn scan_symbol_command_or_literal(&mut self) -> Option<Vec<AtomId>> {
        self.expand_unicode();
        let token = self.get();
        if token.is_empty() {
            return None;
        }
        // `~` in text is TeX's no-break space (written back as `~`)
        if token == "~" && self.parse_mode() == ParseMode::Text {
            let style = self.style();
            let id = new_text(&mut self.tree, "~", "\u{a0}", &style);
            self.tree.atom_mut(id).verbatim_latex = Some(token);
            return Some(vec![id]);
        }
        if is_literal(Some(&token)) {
            let mode = self.parse_mode();
            let style = self.style();
            let result = create_atom(&mut self.tree, mode, &token, style)?;
            if !token.is_ascii() {
                self.tree.typed.insert(result);
            }
            if self.tree.atom(result).is_function && self.smart_fence {
                if let Some(fence) = self.scan_smart_fence() {
                    return Some(vec![result, fence]);
                }
            }
            return Some(vec![result]);
        }
        if token.starts_with('\\') {
            return self.scan_symbol_or_command(&token);
        }
        if token == "<space>" {
            if self.parse_mode() == ParseMode::Text {
                let style = self.style();
                return Some(vec![new_text(&mut self.tree, " ", " ", &style)]);
            }
            return None;
        }
        if token == "<}>" {
            self.on_error("unbalanced-braces", None);
        } else {
            self.on_error("unexpected-token", Some(&token));
        }
        None
    }
}
