//! The candidates for a command being typed (ui/kernel/src/kernel/latex-commands/completion.ts): the editor's command
//! catalogue (the command table's rows, with their templates) and the table's commands, ranked by fuzzy match tier
//! (Overleaf's ranking: CodeMirror's fuzzy score), then the command's corpus frequency.

use std::collections::HashMap;
use std::sync::OnceLock;
use typeset::commands::CatalogueRow;

/// The catalogue rows (the command table's).
pub(crate) fn catalogue() -> &'static [CatalogueRow] {
    static ROWS: OnceLock<Vec<CatalogueRow>> = OnceLock::new();
    ROWS.get_or_init(typeset::commands::catalogue)
}

pub(crate) fn frequency(command: &str) -> f64 {
    static FREQUENCY: OnceLock<HashMap<String, f64>> = OnceLock::new();
    FREQUENCY
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../../resources/symbols/command-frequency.json"
            ))
            .expect("the frequencies are JSON")
        })
        .get(command)
        .copied()
        .unwrap_or(0.0)
}

/// The sample formula a bare command's cell draws, where it is not the command itself (completion-previews.json).
pub(crate) fn native_preview(command: &str) -> String {
    static PREVIEWS: OnceLock<HashMap<String, String>> = OnceLock::new();
    PREVIEWS
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../../resources/symbols/completion-previews.json"
            ))
            .expect("the previews are JSON")
        })
        .get(command)
        .cloned()
        .unwrap_or_else(|| command.to_string())
}

/// The command table's math commands, with their backslash (the parser's commands, symbols and macros).
pub(crate) fn native_commands() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names: Vec<String> = Vec::new();
        // the commands a formula draws: not text-mode commands, not the characters typed as themselves (a, +), not
        // environments (written with \begin, which the catalogue's templates offer); not what only a table or a
        // document has (rules, cells spanning columns, definitions, lengths), not the pieces other commands are
        // built of, not the placeholder
        let commands = typeset::commands::all().filter(|c| {
            use typeset::commands::{Structure, What};
            c.mode != typeset::commands::Mode::Text
                && !c.piece
                && !matches!(
                    c.what,
                    What::Character(_)
                        | What::Environment(_)
                        | What::Structure(
                            Structure::TableRule(_)
                                | Structure::Cell(_)
                                | Structure::MacroDefinition { .. }
                                | Structure::LengthSetting { .. }
                                | Structure::Placeholder
                        )
                )
        });
        for c in commands {
            for name in c.names {
                let written = format!("\\{name}");
                if name
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic())
                    && !names.contains(&written)
                {
                    names.push(written);
                }
            }
        }
        names
    })
}

/// TeX's infix commands (\over, \choose, ...): deprecated, never suggested.
const INFIX: [&str; 9] = [
    "\\over",
    "\\atop",
    "\\choose",
    "\\brace",
    "\\brack",
    "\\above",
    "\\overwithdelims",
    "\\atopwithdelims",
    "\\abovewithdelims",
];

const GAP: f64 = -1100.0;
const NOT_START: f64 = -700.0;
const CASE_FOLD: f64 = -200.0;
const BY_WORD: f64 = -100.0;
const NOT_FULL: f64 = -100.0;

/// CodeMirror's FuzzyMatcher.match score (@codemirror/autocomplete, MIT): higher is better, None no match.
pub fn fuzzy_score(word: &str, pattern: &str) -> Option<f64> {
    if pattern.is_empty() {
        return Some(NOT_FULL);
    }
    let w: Vec<u32> = word.encode_utf16().map(u32::from).collect();
    let chars: Vec<u32> = pattern.encode_utf16().map(u32::from).collect();
    if w.len() < chars.len() {
        return None;
    }
    let folded: Vec<u32> = pattern
        .chars()
        .map(|c| {
            let upper: String = c.to_uppercase().collect();
            let f = if upper == c.to_string() {
                c.to_lowercase().collect::<String>()
            } else {
                upper
            };
            f.encode_utf16().next().map_or(0, u32::from)
        })
        .collect();
    let len = chars.len();
    if len == 1 {
        let first = w[0];
        let mut score = if w.len() == 1 { 0.0 } else { NOT_FULL };
        if first == chars[0] {
        } else if first == folded[0] {
            score += CASE_FOLD;
        } else {
            return None;
        }
        return Some(score);
    }
    let direct = word
        .find(pattern)
        .map(|byte| word[..byte].encode_utf16().count() as isize)
        .unwrap_or(-1);
    if direct == 0 {
        return Some(if w.len() == len { 0.0 } else { NOT_FULL });
    }
    let mut any: Vec<usize> = vec![0; len];
    let mut any_to = 0;
    if direct < 0 {
        for (i, &next) in w.iter().enumerate().take(200) {
            if any_to >= len {
                break;
            }
            if next == chars[any_to] || next == folded[any_to] {
                any[any_to] = i;
                any_to += 1;
            }
        }
        if any_to < len {
            return None;
        }
    }
    let mut by_word: Vec<usize> = Vec::new();
    let mut by_word_to = 0;
    let mut by_word_folded = false;
    let (mut adjacent_to, mut adjacent_start, mut adjacent_end) = (0usize, -1isize, -1isize);
    let has_lower = word.chars().any(|c| c.is_ascii_lowercase());
    let mut word_adjacent = true;
    let mut prev_type = 0;
    for (i, &next) in w.iter().enumerate().take(200) {
        if by_word_to >= len {
            break;
        }
        if direct < 0 && adjacent_to < len {
            if next == chars[adjacent_to] || next == folded[adjacent_to] {
                if adjacent_to == 0 {
                    adjacent_start = i as isize;
                }
                adjacent_end = i as isize + 1;
                adjacent_to += 1;
            } else {
                adjacent_to = 0;
            }
        }
        let ty = if (48..=57).contains(&next) || (97..=122).contains(&next) {
            2
        } else if (65..=90).contains(&next) {
            1
        } else {
            0
        };
        if i == 0 || (ty == 1 && has_lower) || (prev_type == 0 && ty != 0) {
            if chars[by_word_to] == next {
                by_word.push(i);
                by_word_to += 1;
            } else if folded[by_word_to] == next {
                by_word_folded = true;
                by_word.push(i);
                by_word_to += 1;
            } else if !by_word.is_empty() {
                word_adjacent = false;
            }
        }
        prev_type = ty;
    }
    let n = w.len() as f64;
    if by_word_to == len && by_word[0] == 0 && word_adjacent {
        return Some(BY_WORD + if by_word_folded { CASE_FOLD } else { 0.0 } - n);
    }
    if adjacent_to == len && adjacent_start == 0 {
        return Some(
            CASE_FOLD - n
                + if adjacent_end == w.len() as isize {
                    0.0
                } else {
                    NOT_FULL
                },
        );
    }
    if direct > -1 {
        return Some(NOT_START - n);
    }
    if adjacent_to == len {
        return Some(CASE_FOLD + NOT_START - n);
    }
    if by_word_to == len {
        return Some(
            BY_WORD
                + if by_word_folded { CASE_FOLD } else { 0.0 }
                + NOT_START
                + if word_adjacent { 0.0 } else { GAP }
                - n,
        );
    }
    if len == 2 {
        return None;
    }
    Some(if any[0] > 0 { NOT_START } else { 0.0 } + CASE_FOLD + GAP - n)
}

/// The order of JavaScript's localeCompare for commands: letters compared without case first, then a lowercase letter
/// before its capital.
fn locale_order(a: &str, b: &str) -> std::cmp::Ordering {
    let fold = |s: &str| s.to_lowercase();
    fold(a).cmp(&fold(b)).then_with(|| {
        let case = |s: &str| s.chars().map(|c| c.is_uppercase()).collect::<Vec<bool>>();
        case(a).cmp(&case(b))
    })
}

/// A candidate: the command it stands for (a catalogue row's, or the command itself), the LaTeX it inserts, and the id
/// its uses are counted under (the row's, or `mathlive-native:` and the command, as today).
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: String,
    pub command: String,
    pub latex: String,
    /// what the candidate's cell draws (empty: the command draws nothing by itself)
    pub preview: String,
    score: f64,
}

/// A command's uses: when (ms since 1970, the last 12) and whether the user pinned it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    pub recent_uses: Vec<u64>,
    pub pinned: bool,
}

/// The user's history the candidates follow: the setting, and the uses by candidate id.
#[derive(Debug, Clone, PartialEq)]
pub struct Personal {
    pub enabled: bool,
    pub usage: HashMap<String, Usage>,
}

impl Default for Personal {
    fn default() -> Self {
        Personal {
            enabled: true,
            usage: HashMap::new(),
        }
    }
}

impl Personal {
    /// A use of a candidate now (recordCommand): the last 12 are kept.
    pub fn record(&mut self, id: &str, now: u64) {
        let usage = self.usage.entry(id.to_string()).or_default();
        usage.recent_uses.push(now);
        let extra = usage.recent_uses.len().saturating_sub(12);
        usage.recent_uses.drain(..extra);
    }

    /// The boost of a candidate (kernelPersonalBoost): its uses halving every 30 days, at most 2; 50 when pinned.
    fn boost(&self, id: &str, now: u64) -> f64 {
        let Some(usage) = self.usage.get(id).filter(|_| self.enabled) else {
            return 0.0;
        };
        let decayed: f64 = usage
            .recent_uses
            .iter()
            .map(|&t| 0.5f64.powf(now.saturating_sub(t) as f64 / 2_592_000_000.0))
            .sum();
        (1.0 + decayed).log2().min(2.0) + if usage.pinned { 50.0 } else { 0.0 }
    }
}

/// What completing a command inserts where it differs from the catalogue's template: cases start with one row.
fn completion_template(command: &str) -> Option<&'static str> {
    (command == "\\begin{cases}")
        .then_some("\\begin{cases}\\placeholder{} & \\placeholder{}\\end{cases}")
}

/// The candidates for a typed command (`s` with its backslash), best first: `count` of them (the setting, 6 to 24).
/// `personal` raises what the user chose before (`now`: ms since 1970).
pub fn suggest(s: &str, count: usize, personal: &Personal, now: u64) -> Vec<Candidate> {
    suggest_among(s, count, native_commands(), personal, now)
}

/// The candidates with these commands as the bare ones besides the catalogue (`suggest` passes the table's).
pub fn suggest_among(
    s: &str,
    count: usize,
    natives: &[String],
    personal: &Personal,
    now: u64,
) -> Vec<Candidate> {
    if !s.starts_with('\\') || s.len() < 2 {
        return Vec::new();
    }
    let raw_query = &s[1..];
    let query = raw_query.to_lowercase();
    const LITERAL_DELIMITERS: [&str; 12] = [
        "\\langle", "\\rangle", "\\lfloor", "\\rfloor", "\\lceil", "\\rceil", "\\lvert", "\\rvert",
        "\\lVert", "\\rVert", "\\vert", "\\Vert",
    ];
    let exact_literal_delimiter = LITERAL_DELIMITERS.contains(&s);
    let exact_atomic_native = s == "\\partial";
    let tie_break = |kind: &str, priority: f64| -> f64 {
        (match kind {
            "primary" => 0.002,
            "variant" => -0.002,
            _ => 0.0,
        }) + priority * 1e-6
    };
    let parameterized: Vec<&str> = catalogue()
        .iter()
        .filter(|r| r.exact && r.template.contains("\\placeholder{}"))
        .map(|r| r.command.as_str())
        .collect();
    const BARE_OPERATORS: [&str; 9] = [
        "\\int", "\\iint", "\\iiint", "\\oint", "\\oiint", "\\oiiint", "\\sum", "\\prod", "\\lim",
    ];
    let mut results: Vec<Candidate> = Vec::new();
    let mut add = |id: String, command: &str, latex: &str, preview: String, score: f64| {
        let latex = completion_template(command).map_or(latex.to_string(), str::to_string);
        let score = score + personal.boost(&id, now);
        match results.iter_mut().find(|c| c.latex == latex) {
            Some(old) => {
                if score > old.score {
                    old.score = score;
                    old.id = id;
                    old.command = command.to_string();
                    old.preview = preview;
                }
            }
            None => results.push(Candidate {
                id,
                command: command.to_string(),
                latex,
                preview,
                score,
            }),
        }
    };
    let native_id = |command: &str| format!("mathlive-native:{command}");
    if exact_literal_delimiter {
        add(format!("mathlive-literal:{s}"), s, s, s.to_string(), 6000.0);
    }
    for r in catalogue() {
        if !r.command.starts_with('\\') {
            continue;
        }
        let name = &r.command[1..];
        if exact_literal_delimiter || (exact_atomic_native && r.command == s && r.template != s) {
            continue;
        }
        let mut found = fuzzy_score(name, raw_query);
        if found == Some(0.0) && !r.exact {
            found = Some(NOT_FULL);
        }
        if found.is_none()
            && query.chars().count() >= 3
            && r.words.iter().any(|word| {
                word.to_lowercase()
                    .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
                    .any(|term| term.starts_with(&query))
            })
        {
            found = Some(-3000.0);
        }
        let Some(m) = found else { continue };
        add(
            r.id.clone(),
            &r.command,
            &r.template,
            r.preview.clone(),
            m + frequency(&r.command)
                + tie_break(
                    if r.exact { "primary" } else { "variant" },
                    f64::from(r.priority),
                ),
        );
    }
    for command in natives {
        if INFIX.contains(&command.as_str()) {
            continue;
        }
        // (the name after its first character, the backslash)
        let name: String = command.chars().skip(1).collect();
        let Some(m) = fuzzy_score(&name, raw_query) else {
            continue;
        };
        if matches!(command.as_str(), "\\emph" | "\\error" | "\\the")
            || command.starts_with("\\vtx")
            || command.starts_with("\\kernel")
        {
            continue;
        }
        if parameterized.contains(&command.as_str())
            && !BARE_OPERATORS.contains(&command.as_str())
            && !(exact_atomic_native && command == s)
        {
            continue;
        }
        add(
            native_id(command),
            command,
            command,
            native_preview(command),
            m + frequency(command) + tie_break("native", 0.0),
        );
    }
    results.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                a.command
                    .encode_utf16()
                    .count()
                    .cmp(&b.command.encode_utf16().count()),
            )
            .then(locale_order(&a.command, &b.command))
    });
    // once the query is refined (\bet), the literal typed prefix decides
    if s.chars().count() >= 4 && results.iter().any(|r| r.command.starts_with(s)) {
        results.retain(|r| r.command.starts_with(s));
    }
    results.into_iter().take(count.clamp(6, 24)).collect()
}
