//! The JSON of an atom (Atom.toJson and the overrides of the atom classes), used to compare the tree with the
//! TypeScript parser's. Ported from ui/kernel/src/kernel/core/atom-class.ts and atoms/*.ts.

use serde_json::{Map, Value};

use super::atom::{AtomId, AtomKind, Tree};
use super::atoms::{array, macro_atom, placeholder, simple, structures};
use super::types::{Argument, AtomType, BranchName, ColumnFormat, GapValue, ParseMode};

impl Tree {
    /// Atom.toJson: the atom and its branches (without their `first` atoms); a plain `mord` with only a value is
    /// its value string.
    pub fn to_json(&self, id: AtomId) -> Value {
        let a = self.atom(id);
        if let AtomKind::Latex { .. } = a.kind {
            return simple::latex_json(self, id);
        }
        let base = self.base_json(id);
        let map = match base {
            Value::Object(m) => m,
            Value::String(s) => {
                if matches!(a.kind, AtomKind::Plain) {
                    return Value::String(s);
                }
                // a subclass spreads the string: its characters by index
                s.chars()
                    .enumerate()
                    .map(|(i, c)| (i.to_string(), Value::String(c.to_string())))
                    .collect()
            }
            other => return other,
        };
        let map = match &a.kind {
            AtomKind::Accent { .. } => simple::accent_json(self, id, map),
            AtomKind::Array(_) => array::array_json(self, id, map),
            AtomKind::Box(_) => structures::box_json(self, id, map),
            AtomKind::Chem { .. } => structures::chem_json(self, id, map),
            AtomKind::MiddleDelim { .. } | AtomKind::SizedDelim { .. } => {
                structures::delim_json(self, id, map)
            }
            AtomKind::Enclose(_) => structures::enclose_json(self, id, map),
            AtomKind::ExtensibleSymbol { .. } | AtomKind::Operator { .. } => {
                structures::operator_json(self, id, map)
            }
            AtomKind::Genfrac(_) => structures::genfrac_json(self, id, map),
            AtomKind::LeftRight { .. } => structures::leftright_json(self, id, map),
            AtomKind::Macro(_) => macro_atom::macro_json(self, id, map),
            AtomKind::MacroArgument { .. } => macro_atom::macro_argument_json(self, id, map),
            AtomKind::Overlap { .. } => simple::overlap_json(self, id, map),
            AtomKind::Overunder(_) => structures::overunder_json(self, id, map),
            AtomKind::Phantom { .. } => simple::phantom_json(self, id, map),
            AtomKind::Prompt { .. } => placeholder::prompt_json(self, id, map),
            AtomKind::Spacing { .. } => simple::spacing_json(self, id, map),
            AtomKind::Tooltip { .. } => simple::tooltip_json(self, id, map),
            _ => map,
        };
        Value::Object(map)
    }

    /// The JSON of the Atom class itself.
    fn base_json(&self, id: AtomId) -> Value {
        let a = self.atom(id);
        let mut m = Map::new();
        if let Some(t) = a.type_ {
            m.insert("type".into(), Value::String(t.as_str().into()));
        }
        if a.mode != ParseMode::Math {
            m.insert("mode".into(), Value::String(a.mode.as_str().into()));
        }
        if !a.command.is_empty() && Some(&a.command) != a.value.as_ref() {
            m.insert("command".into(), Value::String(a.command.clone()));
        }
        if let Some(v) = &a.value {
            m.insert("value".into(), Value::String(v.clone()));
        }
        if !a.style.is_empty() {
            m.insert("style".into(), a.style.to_json());
        }
        if let Some(v) = &a.verbatim_latex {
            m.insert("verbatimLatex".into(), Value::String(v.clone()));
        }
        if let Some(p) = a.subsup_placement {
            m.insert("subsupPlacement".into(), Value::String(p.as_str().into()));
        }
        if a.explicit_subsup_placement {
            m.insert("explicitSubsupPlacement".into(), Value::Bool(true));
        }
        if a.is_function {
            m.insert("isFunction".into(), Value::Bool(true));
        }
        if a.display_contains_highlight {
            m.insert("displayContainsHighlight".into(), Value::Bool(true));
        }
        if a.skip_boundary {
            m.insert("skipBoundary".into(), Value::Bool(true));
        }
        if a.capture_selection {
            m.insert("captureSelection".into(), Value::Bool(true));
        }
        if let Some(args) = &a.args {
            m.insert("args".into(), self.arguments_json(args));
        }
        for name in BranchName::ALL {
            if let Some(atoms) = a.branches.get(name) {
                let list: Vec<Value> = atoms
                    .iter()
                    .filter(|&&x| !self.is(x, AtomType::First))
                    .map(|&x| self.to_json(x))
                    .collect();
                m.insert(name.as_str().into(), Value::Array(list));
            }
        }
        if a.type_ == Some(AtomType::Mord) && m.len() == 2 {
            if let Some(Value::String(v)) = m.get("value") {
                return Value::String(v.clone());
            }
        }
        Value::Object(m)
    }

    /// argumentsToJson
    pub fn arguments_json(&self, args: &[Option<Argument>]) -> Value {
        Value::Array(
            args.iter()
                .map(|arg| match arg {
                    None => Value::String("<null>".into()),
                    Some(Argument::Atoms(atoms)) if !atoms.is_empty() => {
                        let mut m = Map::new();
                        m.insert(
                            "atoms".into(),
                            Value::Array(atoms.iter().map(|&x| self.to_json(x)).collect()),
                        );
                        Value::Object(m)
                    }
                    Some(Argument::Atoms(_)) => Value::Array(Vec::new()),
                    Some(Argument::Group(atoms)) => {
                        let mut m = Map::new();
                        m.insert(
                            "group".into(),
                            Value::Array(atoms.iter().map(|&x| self.to_json(x)).collect()),
                        );
                        Value::Object(m)
                    }
                    Some(Argument::String(s)) => Value::String(s.clone()),
                    Some(Argument::Value(v)) => v.to_json(),
                    Some(Argument::BBox(b)) => b.to_json(),
                    Some(Argument::ColSpec(c)) => Value::Array(
                        c.columns
                            .iter()
                            .map(|col| {
                                let mut m = Map::new();
                                match col {
                                    ColumnFormat::Align(a) => {
                                        m.insert("align".into(), Value::String(a.clone()))
                                    }
                                    ColumnFormat::Separator(s) => {
                                        m.insert("separator".into(), Value::String(s.clone()))
                                    }
                                    ColumnFormat::Gap(GapValue::Width(w)) => {
                                        m.insert("gap".into(), super::js::num(*w))
                                    }
                                    ColumnFormat::Gap(GapValue::Atoms(a)) => m.insert(
                                        "gap".into(),
                                        Value::Array(a.iter().map(|&x| self.to_json(x)).collect()),
                                    ),
                                };
                                Value::Object(m)
                            })
                            .collect(),
                    ),
                })
                .collect(),
        )
    }
}

/// The JSON of an atom of a tree (Tree::to_json).
pub fn to_json(tree: &Tree, id: AtomId) -> Value {
    tree.to_json(id)
}
