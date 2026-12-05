//! The items of LaTeX the judgment reads (judgment.ts, tokenize): letter runs, numbers, spaces, scripts, groups and
//! commands with their arguments, the arguments that are styles or names copied verbatim.

use super::dictionary::LEGACY_OPERATOR_UNITS;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Child {
    pub(super) in_script: Option<bool>,
    pub(super) in_subscript: Option<bool>,
    pub(super) exponent_of_e: Option<bool>,
}

#[derive(Debug, Clone)]
pub(super) enum Part {
    Raw(String),
    Branch(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Ws,
    Run,
    Number,
    Space,
    Slash,
    Cdot,
    Open,
    Script,
    Group,
    Command,
    Styled,
    Other,
}

#[derive(Debug, Clone)]
pub(super) struct Item {
    pub(super) kind: Kind,
    pub(super) raw: String,
    /// Letters of a run, or of the argument of \mathrm / legacy \operatorname.
    pub(super) text: Option<String>,
    /// Command name without the backslash.
    pub(super) name: Option<String>,
    /// '^' or '_'
    pub(super) which: Option<char>,
    /// Script body without braces.
    pub(super) body: Option<String>,
    pub(super) parts: Vec<Part>,
    pub(super) legacy_unit: bool,
}

impl Item {
    pub(super) fn new(kind: Kind, raw: String) -> Item {
        Item {
            kind,
            raw,
            text: None,
            name: None,
            which: None,
            body: None,
            parts: Vec::new(),
            legacy_unit: false,
        }
    }
}

// Commands whose arguments are a style or text the user chose, or are not math at all: copied verbatim.
pub(super) const VERBATIM_ARGUMENT_COMMANDS: [&str; 58] = [
    "text",
    "textrm",
    "textit",
    "textbf",
    "textsf",
    "texttt",
    "textnormal",
    "textup",
    "mbox",
    "hbox",
    "mathrm",
    "mathit",
    "mathbf",
    "mathsf",
    "mathtt",
    "mathbb",
    "mathcal",
    "mathscr",
    "mathfrak",
    "mathnormal",
    "mathbfit",
    "mathsfit",
    "boldsymbol",
    "bm",
    "pmb",
    "symrm",
    "symit",
    "symbf",
    "symsf",
    "symtt",
    "symbb",
    "symcal",
    "symfrak",
    "symnormal",
    "operatorname",
    "operatorname*",
    "ce",
    "pu",
    "color",
    "textcolor",
    "colorbox",
    "fcolorbox",
    "hspace",
    "vspace",
    "kern",
    "mkern",
    "mskip",
    "hskip",
    "rule",
    "raisebox",
    "label",
    "tag",
    "ref",
    "eqref",
    "href",
    "url",
    "begin",
    "end",
];
pub(super) const MORE_VERBATIM: [&str; 3] = ["placeholder", "fbox", "framebox"];

pub(super) fn verbatim_command(name: &str) -> bool {
    VERBATIM_ARGUMENT_COMMANDS.contains(&name) || MORE_VERBATIM.contains(&name)
}

// Optional arguments that are dimensions or positions: copied verbatim; and \genfrac's leading arguments.
pub(super) const OPTIONAL_VERBATIM_COMMANDS: [&str; 4] =
    ["framebox", "rule", "overbracket", "underbracket"];

pub(super) fn leading_verbatim_arguments(name: &str) -> usize {
    if name == "genfrac" {
        4
    } else {
        0
    }
}

// Commands whose first argument is a name, not math.
pub(super) const NAME_ARGUMENT_COMMANDS: [&str; 7] = [
    "class",
    "cssId",
    "htmlClass",
    "htmlId",
    "htmlStyle",
    "htmlData",
    "data",
];

pub(super) const SPACE_COMMANDS: [&str; 10] = [
    " ",
    ",",
    ":",
    ";",
    "quad",
    "qquad",
    "enspace",
    "thinspace",
    "medspace",
    "thickspace",
];

pub(super) fn delimiter_size_command(name: &str) -> bool {
    matches!(
        name,
        "left"
            | "right"
            | "middle"
            | "bigl"
            | "bigr"
            | "Bigl"
            | "Bigr"
            | "biggl"
            | "biggr"
            | "Biggl"
            | "Biggr"
            | "big"
            | "Big"
            | "bigg"
            | "Bigg"
    )
}

pub(super) type Src = [char];

pub(super) fn string(s: &Src) -> String {
    s.iter().collect()
}

pub(super) fn letter(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphabetic())
}

pub(super) fn read_braced(s: &Src, open: usize) -> Option<(String, usize)> {
    let mut depth = 0;
    let mut index = open;
    while index < s.len() {
        let c = s[index];
        if c == '\\' {
            index += 2;
            continue;
        }
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return Some((string(&s[open + 1..index]), index + 1));
            }
        }
        index += 1;
    }
    None
}

pub(super) fn read_control_sequence(s: &Src, start: usize) -> usize {
    let mut end = start + 1;
    if letter(s.get(end)) {
        while letter(s.get(end)) {
            end += 1;
        }
    } else {
        end = s.len().min(end + 1);
    }
    end
}

pub(super) fn skip_whitespace(s: &Src, start: usize) -> usize {
    let mut index = start;
    while s.get(index).is_some_and(|c| c.is_whitespace()) {
        index += 1;
    }
    index
}

pub(super) fn all_letters(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphabetic())
}

pub(super) fn styled_letters(name: &str, argument: &str) -> Option<String> {
    if name == "mathrm" || name == "textrm" {
        return all_letters(argument).then(|| argument.to_string());
    }
    if name == "operatorname" {
        let a = argument.trim();
        if let Some(inner) = a
            .strip_prefix("\\mathrm{")
            .and_then(|r| r.strip_suffix('}'))
        {
            return all_letters(inner).then(|| inner.to_string());
        }
        return all_letters(a).then(|| a.to_string());
    }
    None
}

/// A dimension after a position: `\s*[-+]?(\d+\.?\d*|\.\d+)\s*[a-z]{2}`; its length.
pub(super) fn dimension(s: &Src, start: usize) -> Option<usize> {
    let mut i = skip_whitespace(s, start);
    if matches!(s.get(i), Some('-' | '+')) {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let b = *i;
        while s.get(*i).is_some_and(|c| c.is_ascii_digit()) {
            *i += 1;
        }
        *i > b
    };
    if digits(&mut i) {
        if s.get(i) == Some(&'.') {
            i += 1;
            digits(&mut i);
        }
    } else if s.get(i) == Some(&'.') {
        i += 1;
        if !digits(&mut i) {
            return None;
        }
    } else {
        return None;
    }
    i = skip_whitespace(s, i);
    (s.get(i).is_some_and(|c| c.is_ascii_lowercase())
        && s.get(i + 1).is_some_and(|c| c.is_ascii_lowercase()))
    .then_some(i + 2 - start)
}

/// One delimiter token: `\s*(\\[A-Za-z]+|\\.|[^\s\\])`; where it ends.
pub(super) fn delimiter_token(s: &Src, start: usize) -> Option<usize> {
    let i = skip_whitespace(s, start);
    match s.get(i) {
        Some('\\') if letter(s.get(i + 1)) => {
            let mut e = i + 1;
            while letter(s.get(e)) {
                e += 1;
            }
            Some(e)
        }
        Some('\\') => s.get(i + 1).map(|_| i + 2),
        Some(c) if !c.is_whitespace() => Some(i + 1),
        _ => None,
    }
}

// The delimiters and dimension after TeX's \above and \abovewithdelims: their length.
pub(super) fn infix_dimension(name: &str, s: &Src, end: usize) -> Option<usize> {
    match name {
        "above" => dimension(s, end),
        "abovewithdelims" => {
            let a = delimiter_token(s, end)?;
            let b = delimiter_token(s, a)?;
            dimension(s, b).map(|l| b + l - end)
        }
        _ => None,
    }
}

pub(super) fn tokenize(source: &str) -> Vec<Item> {
    let s: Vec<char> = source.chars().collect();
    let mut items: Vec<Item> = Vec::new();
    let mut index = 0;
    while index < s.len() {
        let c = s[index];
        let start = index;
        if c.is_whitespace() {
            index = skip_whitespace(&s, index);
            items.push(Item::new(Kind::Ws, string(&s[start..index])));
            continue;
        }
        if c.is_ascii_alphabetic() {
            while letter(s.get(index)) {
                index += 1;
            }
            let raw = string(&s[start..index]);
            let mut item = Item::new(Kind::Run, raw.clone());
            item.text = Some(raw);
            items.push(item);
            continue;
        }
        if c.is_ascii_digit() {
            while s.get(index).is_some_and(|c| c.is_ascii_digit()) {
                index += 1;
            }
            if s.get(index) == Some(&'.') && s.get(index + 1).is_some_and(|c| c.is_ascii_digit()) {
                index += 1;
                while s.get(index).is_some_and(|c| c.is_ascii_digit()) {
                    index += 1;
                }
            }
            items.push(Item::new(Kind::Number, string(&s[start..index])));
            continue;
        }
        let single = match c {
            '/' => Some(Kind::Slash),
            '·' => Some(Kind::Cdot),
            '~' => Some(Kind::Space),
            '(' | '[' => Some(Kind::Open),
            _ => None,
        };
        if let Some(kind) = single {
            items.push(Item::new(kind, c.to_string()));
            index += 1;
            continue;
        }
        if c == '{' {
            let Some((content, end)) = read_braced(&s, index) else {
                items.push(Item::new(Kind::Other, string(&s[index..])));
                break;
            };
            index = end;
            let mut item = Item::new(Kind::Group, string(&s[start..index]));
            item.parts = vec![
                Part::Raw("{".into()),
                Part::Branch(content),
                Part::Raw("}".into()),
            ];
            items.push(item);
            continue;
        }
        if c == '^' || c == '_' {
            let body_start = skip_whitespace(&s, index + 1);
            let mut parts = vec![Part::Raw(string(&s[index..body_start]))];
            let body;
            if s.get(body_start) == Some(&'{') {
                let Some((content, end)) = read_braced(&s, body_start) else {
                    items.push(Item::new(Kind::Other, string(&s[index..])));
                    break;
                };
                body = content;
                parts.push(Part::Raw("{".into()));
                parts.push(Part::Branch(body.clone()));
                parts.push(Part::Raw("}".into()));
                index = end;
            } else if s.get(body_start) == Some(&'\\') {
                let mut end = read_control_sequence(&s, body_start);
                if s.get(end) == Some(&'{') && s.get(end + 1) == Some(&'}') {
                    end += 2;
                }
                body = string(&s[body_start..end]);
                parts.push(Part::Raw(body.clone()));
                index = end;
            } else {
                body = s.get(body_start).map(|c| c.to_string()).unwrap_or_default();
                parts.push(Part::Raw(body.clone()));
                index = s.len().min(body_start + 1);
            }
            let mut item = Item::new(Kind::Script, string(&s[start..index]));
            item.which = Some(c);
            item.body = Some(body);
            item.parts = parts;
            items.push(item);
            continue;
        }
        if c != '\\' {
            items.push(Item::new(Kind::Other, c.to_string()));
            index += 1;
            continue;
        }

        let mut end = read_control_sequence(&s, index);
        let mut name = string(&s[index + 1..end]);
        if s.get(end) == Some(&'*') && all_letters(&name) {
            name.push('*');
            end += 1;
        }
        if SPACE_COMMANDS.contains(&name.as_str()) {
            index = end;
            items.push(Item::new(Kind::Space, string(&s[start..index])));
            continue;
        }
        if name == "cdot" {
            index = end;
            items.push(Item::new(Kind::Cdot, string(&s[start..index])));
            continue;
        }
        if delimiter_size_command(&name) {
            let delimiter_start = skip_whitespace(&s, end);
            let delimiter_end = if s.get(delimiter_start) == Some(&'\\') {
                read_control_sequence(&s, delimiter_start)
            } else {
                s.len().min(delimiter_start + 1)
            };
            let delimiter = string(&s[delimiter_start..delimiter_end]);
            index = delimiter_end;
            let opening = !matches!(
                name.as_str(),
                "right" | "middle" | "bigr" | "Bigr" | "biggr" | "Biggr"
            );
            let kind = if opening && (delimiter == "(" || delimiter == "[") {
                Kind::Open
            } else {
                Kind::Other
            };
            items.push(Item::new(kind, string(&s[start..index])));
            continue;
        }
        if let Some(length) = infix_dimension(&name, &s, end) {
            index = end + length;
            items.push(Item::new(Kind::Other, string(&s[start..index])));
            continue;
        }

        let verbatim = verbatim_command(&name);
        let mut parts = vec![Part::Raw(string(&s[index..end]))];
        let mut first_argument: Option<String> = None;
        index = end;
        let mut argument = 0;
        loop {
            let argument_start = skip_whitespace(&s, index);
            if s.get(argument_start) == Some(&'[')
                && OPTIONAL_VERBATIM_COMMANDS.contains(&name.as_str())
            {
                let Some(close) = s[argument_start..]
                    .iter()
                    .position(|&c| c == ']')
                    .map(|p| p + argument_start)
                else {
                    break;
                };
                parts.push(Part::Raw(string(&s[index..close + 1])));
                index = close + 1;
                continue;
            }
            if s.get(argument_start) != Some(&'{') {
                break;
            }
            let Some((content, group_end)) = read_braced(&s, argument_start) else {
                break;
            };
            let name_argument =
                first_argument.is_none() && NAME_ARGUMENT_COMMANDS.contains(&name.as_str());
            let leading_verbatim = argument < leading_verbatim_arguments(&name);
            argument += 1;
            if first_argument.is_none() {
                first_argument = Some(content.clone());
            }
            parts.push(Part::Raw(string(&s[index..argument_start])));
            if verbatim || name_argument || leading_verbatim {
                parts.push(Part::Raw(string(&s[argument_start..group_end])));
            } else {
                parts.push(Part::Raw("{".into()));
                parts.push(Part::Branch(content));
                parts.push(Part::Raw("}".into()));
            }
            index = group_end;
        }
        let raw = string(&s[start..index]);
        if verbatim {
            let letters = first_argument
                .as_deref()
                .and_then(|a| styled_letters(&name, a));
            let mut item = Item::new(Kind::Styled, raw);
            item.legacy_unit = name == "operatorname"
                && letters
                    .as_deref()
                    .is_some_and(|l| LEGACY_OPERATOR_UNITS.contains(&l));
            item.text = letters;
            item.name = Some(name);
            items.push(item);
        } else {
            let mut item = Item::new(Kind::Command, raw);
            item.name = Some(name);
            item.parts = parts;
            items.push(item);
        }
    }
    items
}

pub(super) fn next_index(items: &[Item], index: usize) -> Option<usize> {
    (index + 1..items.len()).find(|&c| items[c].kind != Kind::Ws)
}

pub(super) fn previous_index(items: &[Item], index: usize) -> Option<usize> {
    (0..index).rev().find(|&c| items[c].kind != Kind::Ws)
}
