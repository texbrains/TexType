//! The input judgment (ui/kernel/src/typing/judgment.ts): one routine and one dictionary for what typed words turn
//! into (quick escapes: alpha -> \alpha) and what is set upright (units, function names, constants, labels, the
//! differential d). The editor calls it when a typed word is finished; formula normalization calls it for pasted,
//! imported and stored LaTeX (upright only, never quick escapes).
//!
//! The upright rule: a symbol that names one fixed thing is set upright; a symbol that stands for a value stays
//! italic. A spelling that could be either stays italic unless its surroundings show the fixed use.

pub mod dictionary;
mod differentials;
mod tokens;

use dictionary::*;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use tokens::*;

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Automatic upright typography.
    pub upright: bool,
    /// Quick escapes for typed words (alpha, frac, sintheta).
    pub escapes: bool,
    /// The LaTeX was just typed in the editor: quick escapes and the typed-only forms (dx, ii, 30 deg) apply.
    pub typed: bool,
    /// The caret sits right after a letter: that word may still grow (cm -> cmax), so words wait until finished.
    pub defer_letter_runs: bool,
    /// The same judgment with every converted word restored as typed and marked explicit (\mathit{...}).
    pub revert: bool,
}

/// The LaTeX a typed word escapes to (alpha -> \alpha).
fn quick_escape(word: &str) -> Option<String> {
    greek_word(word)
        .or_else(|| symbol_word(word).map(str::to_string))
        .or_else(|| template_word(word))
}

#[derive(Debug, Clone, Copy)]
struct Context {
    top_level: bool,
    in_subscript: bool,
    in_script: bool,
    exponent_of_e: bool,
    upright: bool,
    escapes: bool,
    typed: bool,
    defer_letter_runs: bool,
    revert: bool,
}

// Big operators behave like functions in a chain of names: intx -> \int x.
fn chain_operator(name: &str) -> Option<&'static str> {
    match name {
        "sum" => Some("\\sum"),
        "prod" => Some("\\prod"),
        "int" => Some("\\int"),
        "iint" => Some("\\iint"),
        "iiint" => Some("\\iiint"),
        "oint" => Some("\\oint"),
        _ => None,
    }
}
struct UnitMember {
    text: String,
    certain: bool,
    /// Already \mathrm{...}: confirmed, needs no rewrite.
    upright: bool,
    /// Old \operatorname{km}: confirmed, rewritten to \mathrm{km}.
    legacy: bool,
}

fn unit_member(items: &[Item], index: usize) -> Option<UnitMember> {
    let item = &items[index];
    // m_1 or h(t) is a variable, not a unit.
    if let Some(after) = next_index(items, index).map(|n| &items[n]) {
        if (after.kind == Kind::Script && after.which == Some('_')) || after.kind == Kind::Open {
            return None;
        }
    }
    let text = item.text.clone().unwrap_or_default();
    if item.kind == Kind::Run && is_unit_symbol(&text) {
        return Some(UnitMember {
            certain: is_certain_unit(&text),
            text,
            upright: false,
            legacy: false,
        });
    }
    if item.kind == Kind::Styled && item.text.is_some() && is_unit_symbol(&text) {
        if item.legacy_unit {
            return Some(UnitMember {
                text,
                certain: true,
                upright: false,
                legacy: true,
            });
        }
        if matches!(item.name.as_deref(), Some("mathrm" | "textrm")) {
            return Some(UnitMember {
                text,
                certain: false,
                upright: true,
                legacy: false,
            });
        }
    }
    if item.kind == Kind::Command && item.name.as_deref() == Some("min") && item.parts.len() == 1 {
        return Some(UnitMember {
            text: "min".into(),
            certain: false,
            upright: false,
            legacy: false,
        });
    }
    None
}

/// A space after a number: 72 km/h, 3\times10^8 m/s.
fn follows_number_and_space(items: &[Item], index: usize, space_required: bool) -> bool {
    let mut cursor = previous_index(items, index);
    let mut spaces = 0;
    while let Some(c) = cursor.filter(|&c| items[c].kind == Kind::Space) {
        spaces += 1;
        cursor = previous_index(items, c);
    }
    while let Some(c) =
        cursor.filter(|&c| items[c].kind == Kind::Script && items[c].which == Some('^'))
    {
        cursor = previous_index(items, c);
    }
    (spaces > 0 || !space_required) && cursor.is_some_and(|c| items[c].kind == Kind::Number)
}

/// lg(x), lg x, Re z: an argument follows.
fn argument_follows(items: &[Item], index: usize) -> bool {
    let mut cursor = next_index(items, index);
    while let Some(c) = cursor.filter(|&c| items[c].kind == Kind::Script) {
        cursor = next_index(items, c);
    }
    let Some(c) = cursor else { return false };
    if items[c].kind == Kind::Open {
        return true;
    }
    if items[c].kind != Kind::Space {
        return false;
    }
    next_index(items, c).is_some_and(|a| {
        matches!(
            items[a].kind,
            Kind::Run | Kind::Number | Kind::Command | Kind::Styled | Kind::Group | Kind::Open
        )
    })
}

/// Exponent of e: a variable, i or a sign makes e^{...} the exponential.
fn exponent_is_variable(body: &str) -> bool {
    let content = body.trim();
    if content.is_empty() || content == "\\placeholder{}" {
        return false;
    }
    !content
        .chars()
        .all(|c| c.is_whitespace() || c.is_ascii_digit() || matches!(c, '.' | ',' | '{' | '}'))
}

fn only_item(items: &[Item], index: usize) -> bool {
    items
        .iter()
        .enumerate()
        .all(|(c, item)| c == index || item.kind == Kind::Ws || item.kind == Kind::Space)
}

/// A typed differential word: dx, dt, dtheta at the start of a term.
fn typed_differential(text: &str, context: &Context) -> Option<String> {
    let rest = text.strip_prefix('d').filter(|r| all_letters(r))?;
    // dd is two variables, not the differential of d.
    if rest == "d" {
        return None;
    }
    if rest.len() == 1 {
        return Some(format!("\\mathrm{{d}}{rest}"));
    }
    if context.escapes {
        return greek_word(rest).map(|g| format!("\\mathrm{{d}}{g}"));
    }
    None
}

struct Name {
    latex: String,
    takes_argument: bool,
}

/// A name that may start or continue a chain (sintheta, pir, intx).
fn chain_name(candidate: &str, context: &Context) -> Option<Name> {
    if context.escapes {
        if let Some(g) = greek_word(candidate) {
            return Some(Name {
                latex: g,
                takes_argument: false,
            });
        }
        if let Some(op) = chain_operator(candidate) {
            return Some(Name {
                latex: op.into(),
                takes_argument: true,
            });
        }
    }
    let fixed = fixed_function(candidate)?;
    (context.upright && fixed.certain).then(|| Name {
        latex: fixed.latex.clone(),
        takes_argument: true,
    })
}

fn ends_with_control_word(s: &str) -> bool {
    let letters = s
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_alphabetic())
        .count();
    letters > 0 && s.chars().rev().nth(letters) == Some('\\')
}

fn starts_with_letter(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
}

/// Joins names and letters; a control word must not swallow the letter after it.
fn join_name_parts(parts: &[String]) -> String {
    let mut latex = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 && ends_with_control_word(&latex) && starts_with_letter(part) {
            latex.push(' ');
        }
        latex.push_str(part);
    }
    latex
}

/// A typed word made of names from its start, each right after the previous one, plus an argument:
/// sintheta -> \sin\theta, pir -> \pi r.
fn chain_latex(word: &[char], context: &Context) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let spans = escape_name_spans(word);
    let mut position = 0;
    let mut last_takes_argument = false;
    while position < word.len() {
        let mut found: Option<(usize, Name)> = None;
        let mut end = word.len();
        while end >= position + 2 {
            let candidate = string(&word[position..end]);
            // infty is the symbol's name, not \inf and ty.
            if fixed_function(&candidate).is_some() && within_spans(&spans, position, end) {
                end -= 1;
                continue;
            }
            if let Some(name) = chain_name(&candidate, context) {
                found = Some((end - position, name));
                break;
            }
            end -= 1;
        }
        let Some((length, name)) = found else { break };
        parts.push(name.latex);
        last_takes_argument = name.takes_argument;
        position += length;
    }
    let rest = string(&word[position..]);
    if parts.is_empty() || (parts.len() == 1 && rest.is_empty()) {
        return None;
    }
    if !rest.is_empty() && !last_takes_argument && rest.chars().count() > 1 {
        return None;
    }
    if !rest.is_empty() {
        parts.push(rest);
    }
    Some(join_name_parts(&parts))
}

fn longest_function_name() -> usize {
    fixed_functions()
        .keys()
        .map(|n| n.chars().count())
        .max()
        .unwrap_or(0)
}

// Quick-escape names with a function name inside (infty, setminus, widetilde, degree).
fn shadowing_escape_names() -> &'static [Vec<char>] {
    static NAMES: OnceLock<Vec<Vec<char>>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut seen: HashSet<&str> = HashSet::new();
        escape_names()
            .into_iter()
            .filter(|name| seen.insert(name))
            .filter(|name| {
                fixed_functions()
                    .iter()
                    .any(|(f, e)| e.certain && f != name && name.contains(f.as_str()))
            })
            .map(|n| n.chars().collect())
            .collect()
    })
}

/// Where such escape names are in a typed word.
fn escape_name_spans(word: &[char]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for name in shadowing_escape_names() {
        if name.len() > word.len() {
            continue;
        }
        for at in 0..=word.len() - name.len() {
            if word[at..at + name.len()] == name[..] {
                spans.push((at, at + name.len()));
            }
        }
    }
    spans
}

fn within_spans(spans: &[(usize, usize)], start: usize, end: usize) -> bool {
    spans.iter().any(|&(from, to)| from <= start && end <= to)
}

/// A typed word with certain function names anywhere in it, the letters around them variables and arguments:
/// asin -> a\sin, nlogn -> n\log n, sinxcosx -> \sin x\cos x. At each place the longest name wins.
fn function_word_latex(word: &[char]) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let spans = escape_name_spans(word);
    let mut letters = String::new();
    let mut position = 0;
    let longest = longest_function_name();
    while position < word.len() {
        let mut name: Option<(usize, String)> = None;
        let mut end = word.len().min(position + longest);
        while end >= position + 2 {
            if let Some(fixed) = fixed_function(&string(&word[position..end])) {
                if fixed.certain && !within_spans(&spans, position, end) {
                    name = Some((end - position, fixed.latex.clone()));
                    break;
                }
            }
            end -= 1;
        }
        let Some((length, latex)) = name else {
            letters.push(word[position]);
            position += 1;
            continue;
        };
        if !letters.is_empty() {
            parts.push(std::mem::take(&mut letters));
        }
        parts.push(latex);
        position += length;
    }
    if parts.is_empty() {
        return None;
    }
    if !letters.is_empty() {
        parts.push(letters);
    }
    Some(join_name_parts(&parts))
}

fn classify(items: &[Item], context: &Context) -> (HashMap<usize, String>, HashSet<usize>) {
    let mut replacements: HashMap<usize, String> = HashMap::new();
    let mut exponential_scripts: HashSet<usize> = HashSet::new();
    let mut decided: HashSet<usize> = HashSet::new();
    // Revert mode restores what was typed, marked explicit so it stays.
    let convert = |replacements: &mut HashMap<usize, String>, index: usize, latex: String| {
        let value = if context.revert {
            format!("\\mathit{{{}}}", items[index].raw)
        } else {
            latex
        };
        replacements.insert(index, value);
    };

    // Units: a group of unit symbols joined by /, \cdot or a space, each with an optional exponent, is upright as a
    // whole when one member is certain (or already upright), when it follows a number and a space, or when it is the
    // whole formula.
    if context.upright && !context.defer_letter_runs {
        let mut index = 0;
        while index < items.len() {
            let Some(first) = unit_member(items, index) else {
                index += 1;
                continue;
            };
            let mut members = vec![(index, first)];
            let mut joined_by_operator = false;
            let mut end = index;
            let mut cursor = next_index(items, index);
            loop {
                while let Some(c) =
                    cursor.filter(|&c| items[c].kind == Kind::Script && items[c].which == Some('^'))
                {
                    end = c;
                    cursor = next_index(items, c);
                }
                let mut joiner = cursor;
                let mut operators = 0;
                while let Some(j) = joiner
                    .filter(|&j| matches!(items[j].kind, Kind::Slash | Kind::Cdot | Kind::Space))
                {
                    if items[j].kind != Kind::Space {
                        operators += 1;
                    }
                    joiner = next_index(items, j);
                }
                let next = match joiner {
                    Some(j) if joiner != cursor && operators <= 1 => unit_member(items, j),
                    _ => None,
                };
                let Some(next) = next else { break };
                let j = joiner.expect("checked");
                if operators > 0 {
                    joined_by_operator = true;
                }
                members.push((j, next));
                end = j;
                cursor = next_index(items, j);
            }
            let confirmed = members
                .iter()
                .any(|(_, m)| m.certain || m.legacy || (m.upright && m.text != "d"));
            let whole_formula = context.top_level
                && members.len() >= 2
                && joined_by_operator
                && items.iter().enumerate().all(|(p, item)| {
                    (p >= index && p <= end) || item.kind == Kind::Ws || item.kind == Kind::Space
                });
            if confirmed || follows_number_and_space(items, index, true) || whole_formula {
                for (position, member) in &members {
                    decided.insert(*position);
                    if member.upright || (member.legacy && context.revert) {
                        continue;
                    }
                    convert(
                        &mut replacements,
                        *position,
                        format!("\\mathrm{{{}}}", member.text),
                    );
                }
            }
            index = end + 1;
        }
    }

    for index in 0..items.len() {
        if decided.contains(&index) {
            continue;
        }
        let item = &items[index];
        let next = next_index(items, index);
        let previous = previous_index(items, index);
        let next_is_superscript =
            next.is_some_and(|n| items[n].kind == Kind::Script && items[n].which == Some('^'));

        if item.kind == Kind::Styled
            && item.name.as_deref() == Some("mathrm")
            && item.text.as_deref() == Some("e")
            && next_is_superscript
        {
            exponential_scripts.insert(next.expect("checked"));
            continue;
        }
        if item.kind != Kind::Run {
            continue;
        }
        let text = item.text.clone().expect("a run has letters");

        // Constants, decided at once like the differential d.
        if context.upright {
            if text == "e"
                && next_is_superscript
                && exponent_is_variable(items[next.expect("checked")].body.as_deref().unwrap_or(""))
            {
                convert(&mut replacements, index, "\\mathrm{e}".into());
                exponential_scripts.insert(next.expect("checked"));
                continue;
            }
            if text == "i" {
                let before_previous = previous.and_then(|p| previous_index(items, p));
                let after_exp = previous.is_some_and(|p| items[p].kind == Kind::Open)
                    && before_previous.is_some_and(|b| {
                        items[b].kind == Kind::Command && items[b].name.as_deref() == Some("exp")
                    });
                let complex_number = !context.in_script
                    && previous.is_some_and(|p| items[p].kind == Kind::Number && p + 1 == index)
                    && before_previous.is_none_or(|b| items[b].raw == "+" || items[b].raw == "-")
                    && next.is_none_or(|n| {
                        items[n].kind == Kind::Other || items[n].kind == Kind::Space
                    });
                if context.exponent_of_e || after_exp || complex_number {
                    convert(&mut replacements, index, "\\mathrm{i}".into());
                }
                continue;
            }
        }

        if context.defer_letter_runs {
            continue;
        }
        let previous_kind = previous.map(|p| items[p].kind);

        // Labels: a descriptive subscript word (v_max) or pH anywhere.
        if context.upright
            && context.in_subscript
            && SUBSCRIPT_LABELS.contains(&text.as_str())
            && only_item(items, index)
        {
            convert(&mut replacements, index, format!("\\mathrm{{{text}}}"));
            continue;
        }
        if context.upright && CERTAIN_LABELS.contains(&text.as_str()) {
            convert(&mut replacements, index, format!("\\mathrm{{{text}}}"));
            continue;
        }

        if context.typed {
            // 30 deg -> 30°.
            if context.escapes {
                if let Some(l) = after_number_word(&text)
                    .filter(|_| follows_number_and_space(items, index, false))
                {
                    convert(&mut replacements, index, l.into());
                    continue;
                }
            }
            // ee, ii, jj typed for the constants.
            if context.upright && previous_kind != Some(Kind::Run) {
                if let Some(c) = typed_constant(&text) {
                    convert(&mut replacements, index, c.into());
                    continue;
                }
            }
            // dx, dt, dtheta at the start of a term.
            if context.upright && previous_kind != Some(Kind::Run) {
                if let Some(d) = typed_differential(&text, context) {
                    convert(&mut replacements, index, d);
                    continue;
                }
            }
            // A whole word that is a name: alpha, infty, frac, in.
            if context.escapes {
                if let Some(e) = quick_escape(&text) {
                    convert(&mut replacements, index, e);
                    continue;
                }
            }
        }

        // Functions: certain names always, ambiguous ones (lg, Re) with an argument.
        if context.upright {
            if let Some(f) =
                fixed_function(&text).filter(|f| f.certain || argument_follows(items, index))
            {
                convert(&mut replacements, index, f.latex.clone());
                continue;
            }
        }

        // Names chained from the start of a typed word, and function names anywhere in it. A subscript word is a
        // label (x_{kmax}): there only names at its start.
        if context.typed {
            let word: Vec<char> = text.chars().collect();
            let escape_chain = if context.escapes {
                chain_latex(&word, context)
            } else {
                None
            };
            let chain = escape_chain.or_else(|| {
                if context.in_subscript || !context.upright {
                    chain_latex(&word, context)
                } else {
                    function_word_latex(&word)
                }
            });
            if let Some(c) = chain {
                convert(&mut replacements, index, c);
            }
        }
    }
    (replacements, exponential_scripts)
}

fn process_branch(source: &str, context: &Context) -> String {
    let items = tokenize(source);
    let (replacements, exponential_scripts) = classify(&items, context);
    let render = |parts: &[Part], child: Child| -> String {
        parts
            .iter()
            .map(|part| match part {
                Part::Raw(s) => s.clone(),
                Part::Branch(content) => {
                    let mut c = Context {
                        top_level: false,
                        ..*context
                    };
                    if let Some(v) = child.in_script {
                        c.in_script = v;
                    }
                    if let Some(v) = child.in_subscript {
                        c.in_subscript = v;
                    }
                    if let Some(v) = child.exponent_of_e {
                        c.exponent_of_e = v;
                    }
                    process_branch(content, &c)
                }
            })
            .collect()
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            if let Some(replacement) = replacements.get(&index) {
                // A control word must not swallow a following letter.
                let following = items.get(index + 1).map(|i| i.raw.as_str()).unwrap_or("");
                return if ends_with_control_word(replacement) && starts_with_letter(following) {
                    format!("{replacement} ")
                } else {
                    replacement.clone()
                };
            }
            match item.kind {
                Kind::Script => render(
                    &item.parts,
                    Child {
                        in_script: Some(true),
                        in_subscript: Some(item.which == Some('_')),
                        exponent_of_e: Some(
                            exponential_scripts.contains(&index)
                                || (context.exponent_of_e && item.which == Some('^')),
                        ),
                    },
                ),
                Kind::Group | Kind::Command => render(&item.parts, Child::default()),
                _ => item.raw.clone(),
            }
        })
        .collect()
}

/// The input judgment for a formula's LaTeX. Idempotent.
pub fn apply(source: &str, options: Options) -> String {
    let context = Context {
        top_level: true,
        in_subscript: false,
        in_script: false,
        exponent_of_e: false,
        upright: options.upright,
        escapes: options.escapes,
        typed: options.typed,
        defer_letter_runs: options.defer_letter_runs,
        revert: options.revert,
    };
    if !context.upright && !context.escapes {
        return source.to_string();
    }
    let mut letters = process_branch(source, &context);
    // A typed word split around a function name leaves new words to judge (e^{isinx} -> e^{i\sin x}), so a typed
    // judgment runs until nothing changes.
    if context.typed && !context.revert {
        for _ in 0..3 {
            let again = process_branch(&letters, &context);
            if again == letters {
                break;
            }
            letters = again;
        }
    }
    if !context.upright {
        return letters;
    }
    differentials::normalize_differentials(&letters, context.revert)
}

/// The quick escape of the confirm-escape key: the longest name the typed letters before the caret end with, and
/// only that name (thetaalpha -> theta\alpha). A function name wins over a shorter escape it ends with (sin is not
/// s\in). deg is a degree sign only right after a number. Returns how many trailing letters it replaces.
pub fn escape_word_at_end(letters: &str, after_number: bool) -> Option<(usize, String)> {
    let chars: Vec<char> = letters.chars().collect();
    for start in 0..chars.len() {
        let word = string(&chars[start..]);
        let length = chars.len() - start;
        if start == 0 && after_number {
            if let Some(l) = after_number_word(&word) {
                return Some((length, l.into()));
            }
        }
        if let Some(e) = quick_escape(&word) {
            return Some((length, e));
        }
        if fixed_function(&word).is_some() {
            return None;
        }
    }
    None
}
