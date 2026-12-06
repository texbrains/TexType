//! The editor's catalogue: the rows of the command table's entries (`Command::editor`), one file per toolbar tab the
//! entry's first row belongs to (which tab shows what in which order is the window's arrangement), and the script
//! templates, which are syntax rather than entries.

pub mod arrow;
pub mod calculus;
pub mod common;
pub mod greek;
pub mod matrix;
pub mod physics;
pub mod relation;
pub mod scripts;
pub mod set;
pub mod structure;

use super::{all, Command, What};

/// The toolbar tab a catalogue row belongs to (the window arranges what each tab shows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Common,
    Structure,
    Calculus,
    Matrix,
    Relation,
    Greek,
    Arrow,
    Physics,
    Set,
}

impl Tab {
    /// The tab's name in the catalogue file.
    pub fn key(self) -> &'static str {
        match self {
            Tab::Common => "common",
            Tab::Structure => "structure",
            Tab::Calculus => "calculus",
            Tab::Matrix => "matrix",
            Tab::Relation => "relation",
            Tab::Greek => "greek",
            Tab::Arrow => "arrow",
            Tab::Physics => "physics",
            Tab::Set => "set",
        }
    }
}

/// A row of the editor's catalogue: a candidate and a toolbar template. What a row leaves out follows from its entry:
/// the command is the entry's name, the template the command, the preview the template, the id the command without
/// its backslash; `words` are the words after the English name (which is always the first).
#[derive(Clone, Copy, Debug)]
pub struct Editor {
    pub tab: Tab,
    /// the order among candidates of the same score
    pub priority: u16,
    pub name: &'static str,
    pub name_en: &'static str,
    pub words: &'static [&'static str],
    /// false for a shared variant: found by its command, never claims an exactly typed one
    pub exact: bool,
    pub id: Option<&'static str>,
    pub command: Option<&'static str>,
    pub template: Option<&'static str>,
    pub preview: Option<&'static str>,
}

/// A catalogue row with its defaults filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct CatalogueRow {
    pub exact: bool,
    pub id: String,
    pub command: String,
    pub tab: Tab,
    /// what is inserted: a template with \placeholder{} slots
    pub template: String,
    pub preview: String,
    pub name: String,
    pub name_en: String,
    /// the English name, aliases and keywords
    pub words: Vec<String>,
    pub priority: u16,
}

/// A catalogue row (the catalogue files' rows are written with this and its setters).
pub const fn row(
    tab: Tab,
    priority: u16,
    name: &'static str,
    name_en: &'static str,
    words: &'static [&'static str],
) -> Editor {
    Editor {
        tab,
        priority,
        name,
        name_en,
        words,
        exact: true,
        id: None,
        command: None,
        template: None,
        preview: None,
    }
}

impl Editor {
    pub const fn id(mut self, id: &'static str) -> Editor {
        self.id = Some(id);
        self
    }
    pub const fn command(mut self, command: &'static str) -> Editor {
        self.command = Some(command);
        self
    }
    pub const fn template(mut self, template: &'static str) -> Editor {
        self.template = Some(template);
        self
    }
    pub const fn preview(mut self, preview: &'static str) -> Editor {
        self.preview = Some(preview);
        self
    }
    /// A shared variant (found by its command, never the exact candidate).
    pub const fn variant(mut self) -> Editor {
        self.exact = false;
        self
    }

    /// The row with what it leaves out taken from its entry (a script template has none and writes its command).
    fn resolved(&self, entry: Option<&Command>) -> CatalogueRow {
        let command = match (self.command, entry) {
            (Some(c), _) => c.to_string(),
            (None, Some(e)) => match e.what {
                What::Character(_) => e.names[0].to_string(),
                _ => format!("\\{}", e.names[0]),
            },
            (None, None) => panic!("a script template writes its command"),
        };
        let template = self
            .template
            .map_or_else(|| command.clone(), str::to_string);
        let preview = self
            .preview
            .map_or_else(|| template.clone(), str::to_string);
        let id = self.id.map_or_else(
            || command.trim_start_matches('\\').to_string(),
            str::to_string,
        );
        let words = std::iter::once(self.name_en)
            .chain(self.words.iter().copied())
            .map(str::to_string)
            .collect();
        CatalogueRow {
            exact: self.exact,
            id,
            command,
            tab: self.tab,
            template,
            preview,
            name: self.name.to_string(),
            name_en: self.name_en.to_string(),
            words,
            priority: self.priority,
        }
    }
}

/// Every catalogue row: the script templates, then the entries' rows in table order.
pub fn catalogue() -> Vec<CatalogueRow> {
    let scripts = scripts::ROWS.iter().map(|e| e.resolved(None));
    scripts
        .chain(all().flat_map(|c| c.editor.iter().map(move |e| e.resolved(Some(c)))))
        .collect()
}
