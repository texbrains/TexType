//! The differential d of the input judgment (ui/kernel/src/typing/differentials.ts): derivative fractions,
//! quotients and integral measures set with an upright d (or back to an italic d when the judgment is reverted).
//! The source is read as characters; positions are character indices.

const PROTECTED_TYPOGRAPHY_COMMANDS: [&str; 6] = [
    "text",
    "textnormal",
    "textrm",
    "mathrm",
    "operatorname",
    "mbox",
];

// The esint and rare integral spellings (ui/kernel/src/latex/extended-integrals.ts).
const EXTENDED_INTEGRAL_COMMANDS: [&str; 33] = [
    "oiint",
    "oiiint",
    "intclockwise",
    "varointclockwise",
    "ointctrclockwise",
    "sumint",
    "iiiint",
    "intbar",
    "intBar",
    "fint",
    "cirfnint",
    "awint",
    "intctrclockwise",
    "rppolint",
    "scpolint",
    "npolint",
    "pointint",
    "quatint",
    "intlarhk",
    "intx",
    "intcap",
    "intcup",
    "upint",
    "lowint",
    "idotsint",
    "dotsint",
    "sqint",
    "sqiint",
    "ointclockwise",
    "varointctrclockwise",
    "varoiint",
    "landupint",
    "landdownint",
];

const NON_VARIABLE_COMMANDS: [&str; 29] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "sinh", "cosh", "tanh", "log", "ln", "exp", "lim",
    "max", "min", "det", "gcd", "sum", "prod", "frac", "dfrac", "tfrac", "sqrt", "left", "right",
    "cdot", "times", "div", "partial",
];

const STYLED_VARIABLE_COMMANDS: [&str; 17] = [
    "mathbf",
    "boldsymbol",
    "vec",
    "hat",
    "widehat",
    "bar",
    "overline",
    "tilde",
    "widetilde",
    "mathit",
    "mathrm",
    "mathsf",
    "mathtt",
    "mathbb",
    "mathcal",
    "mathscr",
    "mathfrak",
];

const SPACING_COMMANDS: [&str; 6] = [
    "quad",
    "qquad",
    "enspace",
    "thinspace",
    "medspace",
    "thickspace",
];

type Src = [char];

fn starts_with(s: &Src, at: usize, prefix: &str) -> bool {
    (at..)
        .zip(prefix.chars())
        .all(|(i, c)| s.get(i) == Some(&c))
}

fn text(s: &Src) -> String {
    s.iter().collect()
}

fn is_letter(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphabetic())
}

/// The letter run after a backslash at `at` (empty when none).
fn letters_after(s: &Src, at: usize) -> String {
    s[at + 1..]
        .iter()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect()
}

struct Differentials {
    replacement: &'static str,
}

/// The differential d set upright (italic when `revert`), outside text-like commands.
pub fn normalize_differentials(source: &str, revert: bool) -> String {
    let d = Differentials {
        replacement: if revert { "\\mathit{d}" } else { "\\mathrm{d}" },
    };
    let chars: Vec<char> = source.chars().collect();
    d.outside_protected(&chars)
}

fn read_braced_span(s: &Src, open: usize) -> Option<(usize, usize)> {
    if s.get(open) != Some(&'{') {
        return None;
    }
    let mut depth = 0;
    for (index, &c) in s.iter().enumerate().skip(open) {
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return Some((open, index));
            }
        }
    }
    None
}

fn read_command_end(s: &Src, start: usize) -> usize {
    if s.get(start) != Some(&'\\') {
        return start;
    }
    let mut end = start + 1;
    if is_letter(s.get(end)) {
        while is_letter(s.get(end)) {
            end += 1;
        }
        return end;
    }
    s.len().min(end + 1)
}

fn skip_spacing(s: &Src, start: usize) -> usize {
    let mut index = start;
    while index < s.len() {
        if s[index].is_whitespace() {
            index += 1;
            continue;
        }
        if s[index] == '\\' && matches!(s.get(index + 1), Some(',' | '!' | ':' | ';' | ' ')) {
            index += 2;
            continue;
        }
        if s[index] == '\\' {
            let name = letters_after(s, index);
            if SPACING_COMMANDS.contains(&name.as_str()) {
                index += 1 + name.chars().count();
                continue;
            }
        }
        break;
    }
    index
}

fn read_script_end(s: &Src, start: usize) -> usize {
    let mut index = start;
    while matches!(s.get(index), Some('^' | '_')) {
        index = skip_spacing(s, index + 1);
        if s.get(index) == Some(&'{') {
            let Some((_, close)) = read_braced_span(s, index) else {
                return s.len();
            };
            index = close + 1;
        } else if s.get(index) == Some(&'\\') {
            index = read_command_end(s, index);
        } else if index < s.len() {
            index += 1;
        }
        index = skip_spacing(s, index);
    }
    index
}

/// Where the variable after a d ends, or None.
fn read_variable_end(s: &Src, start: usize) -> Option<usize> {
    let index = skip_spacing(s, start);
    let c = *s.get(index)?;
    if c.is_ascii_alphabetic() {
        if s.get(index + 1).is_some_and(|n| n.is_ascii_alphanumeric()) {
            return None;
        }
        return Some(read_script_end(s, index + 1));
    }
    if c == '{' {
        let (_, close) = read_braced_span(s, index)?;
        return Some(read_script_end(s, close + 1));
    }
    if c == '(' {
        let mut depth = 0;
        for cursor in index..s.len() {
            if s[cursor] == '(' {
                depth += 1;
            } else if s[cursor] == ')' {
                depth -= 1;
                if depth == 0 {
                    return Some(read_script_end(s, cursor + 1));
                }
            }
        }
        return None;
    }
    if c != '\\' {
        return None;
    }
    let command_end = read_command_end(s, index);
    let command = text(&s[index + 1..command_end]);
    if command.is_empty()
        || NON_VARIABLE_COMMANDS.contains(&command.as_str())
        || EXTENDED_INTEGRAL_COMMANDS.contains(&command.as_str())
    {
        return None;
    }
    let mut end = command_end;
    if STYLED_VARIABLE_COMMANDS.contains(&command.as_str()) {
        end = skip_spacing(s, end);
        let (_, close) = read_braced_span(s, end)?;
        end = close + 1;
    }
    Some(read_script_end(s, end))
}

struct Prefix {
    d_index: usize,
    end: usize,
    already_upright: bool,
}

fn read_prefix(s: &Src, allow_bare: bool) -> Option<Prefix> {
    let mut index = skip_spacing(s, 0);
    for written in ["\\mathrm{d}", "\\differentialD"] {
        if starts_with(s, index, written) {
            let end = index + written.chars().count();
            let variable_end = read_variable_end(s, end);
            if variable_end.is_some() || allow_bare {
                return Some(Prefix {
                    d_index: index,
                    end: variable_end.unwrap_or(end),
                    already_upright: true,
                });
            }
            return None;
        }
    }
    if s.get(index) != Some(&'d') {
        return None;
    }
    let d_index = index;
    index = skip_spacing(s, index + 1);
    if s.get(index) == Some(&'^') {
        index = read_script_end(s, index);
    }
    index = skip_spacing(s, index);
    if let Some(end) = read_variable_end(s, index) {
        return Some(Prefix {
            d_index,
            end,
            already_upright: false,
        });
    }
    (allow_bare && index >= s.len()).then_some(Prefix {
        d_index,
        end: index,
        already_upright: false,
    })
}

fn leading_variable_command(s: &Src) -> Option<String> {
    let mut index = skip_spacing(s, 0);
    if starts_with(s, index, "\\mathrm{d}")
        || starts_with(s, index, "\\differentialD")
        || s.get(index) != Some(&'d')
    {
        return None;
    }
    index = skip_spacing(s, index + 1);
    if s.get(index) == Some(&'^') {
        index = read_script_end(s, index);
    }
    index = skip_spacing(s, index);
    if s.get(index) == Some(&'{') {
        let (open, close) = read_braced_span(s, index)?;
        let content = &s[open + 1..close];
        let g = skip_spacing(content, 0);
        if content.get(g) != Some(&'\\') {
            return None;
        }
        return Some(text(&content[g + 1..read_command_end(content, g)]));
    }
    if s.get(index) != Some(&'\\') {
        return None;
    }
    Some(text(&s[index + 1..read_command_end(s, index)]))
}

fn top_level_boundary_before(s: &Src, position: usize) -> usize {
    let (mut brace, mut fence) = (0usize, 0usize);
    for index in (0..position).rev() {
        let c = s[index];
        if c == '}' {
            brace += 1;
        } else if c == '{' {
            brace = brace.saturating_sub(1);
        } else if c == ')' || c == ']' {
            fence += 1;
        } else if c == '(' || c == '[' {
            if fence > 0 {
                fence -= 1;
            } else if brace == 0 {
                return index + 1;
            }
        } else if brace == 0 && fence == 0 && matches!(c, '=' | '+' | '-' | ';' | ',') {
            return index + 1;
        }
    }
    0
}

fn top_level_boundary_after(s: &Src, position: usize) -> usize {
    let (mut brace, mut fence) = (0usize, 0usize);
    for (index, &c) in s.iter().enumerate().skip(position) {
        if c == '{' {
            brace += 1;
        } else if c == '}' {
            brace = brace.saturating_sub(1);
        } else if c == '(' || c == '[' {
            fence += 1;
        } else if c == ')' || c == ']' {
            if fence > 0 {
                fence -= 1;
            } else if brace == 0 {
                return index;
            }
        } else if brace == 0 && fence == 0 && matches!(c, '=' | '+' | '-' | ';' | ',') {
            return index;
        }
    }
    s.len()
}

/// The d's of a run of differentials (dx\,dy) from `start` to `boundary`, if the run reaches it.
fn integral_measure_tail(s: &Src, start: usize, boundary: usize) -> Option<Vec<usize>> {
    let mut d_indices = Vec::new();
    let mut index = skip_spacing(s, start);
    while index < boundary {
        while matches!(s.get(index), Some(',' | '.' | ';')) {
            index += 1;
        }
        if starts_with(s, index, "\\right") {
            index = read_command_end(s, index);
            if s.get(index) == Some(&'\\') {
                index = read_command_end(s, index);
            } else if index < boundary {
                index += 1;
            }
            index = skip_spacing(s, index);
            continue;
        }
        let Some(prefix) = read_prefix(&s[index.min(boundary)..boundary], false) else {
            break;
        };
        if !prefix.already_upright {
            d_indices.push(index + prefix.d_index);
        }
        index = skip_spacing(s, index + prefix.end);
    }
    index = skip_spacing(s, index);
    while matches!(s.get(index), Some(',' | '.' | ';' | ')')) {
        index += 1;
    }
    (index >= boundary && !d_indices.is_empty()).then_some(d_indices)
}

// The letter at `index` belongs to a control word such as \pmod.
fn inside_command_name(s: &Src, index: usize) -> bool {
    let mut cursor = index;
    while cursor > 0 && s[cursor - 1].is_ascii_alphabetic() {
        cursor -= 1;
    }
    cursor > 0 && s[cursor - 1] == '\\'
}

fn is_integral(name: &str) -> bool {
    matches!(name, "iiint" | "iint" | "oint" | "int") || EXTENDED_INTEGRAL_COMMANDS.contains(&name)
}

impl Differentials {
    fn replace_at(&self, s: &Src, positions: &mut [usize]) -> Vec<char> {
        positions.sort_unstable();
        let mut out: Vec<char> = Vec::with_capacity(s.len());
        let mut last = 0;
        for &p in positions.iter() {
            if p < last {
                continue;
            }
            out.extend_from_slice(&s[last..p]);
            out.extend(self.replacement.chars());
            last = p + 1;
        }
        out.extend_from_slice(&s[last..]);
        out
    }

    fn outside_protected(&self, s: &Src) -> String {
        let mut result: Vec<char> = Vec::new();
        let (mut chunk_start, mut index) = (0, 0);
        while index < s.len() {
            if s[index] != '\\' {
                index += 1;
                continue;
            }
            let name = letters_after(s, index);
            let after = index + 1 + name.chars().count();
            if name.is_empty()
                || s.get(after) != Some(&'{')
                || !PROTECTED_TYPOGRAPHY_COMMANDS.contains(&name.as_str())
            {
                index += 1;
                continue;
            }
            let end = read_braced_command(s, index);
            let slice = text(&s[index..end]);
            let semantic_upright = (name == "mathrm" || name == "textrm")
                && ["d", "D", "e", "i", "j"]
                    .iter()
                    .any(|l| slice == format!("\\{name}{{{l}}}"));
            if semantic_upright {
                // canonical one-symbol upright atoms stay in the surrounding chunk
                index = end;
                continue;
            }
            result.extend(self.contextual(&s[chunk_start..index]));
            result.extend_from_slice(&s[index..end]);
            index = end;
            chunk_start = end;
        }
        result.extend(self.contextual(&s[chunk_start..]));
        result.into_iter().collect()
    }

    fn contextual(&self, s: &Src) -> Vec<char> {
        let fractions = self.derivative_fractions(s);
        let quotients = self.direct_quotients(&fractions);
        self.integrals(&quotients)
    }

    fn upright_prefix(&self, s: &Src, allow_bare: bool) -> Vec<char> {
        match read_prefix(s, allow_bare) {
            Some(p) if !p.already_upright => self.replace_at(s, &mut [p.d_index]),
            _ => s.to_vec(),
        }
    }

    fn upright_leading_greek(&self, s: &Src) -> Vec<char> {
        match leading_variable_command(s) {
            Some(c) if crate::judgment::dictionary::greek_names().contains(&c.as_str()) => {
                self.upright_prefix(s, false)
            }
            _ => s.to_vec(),
        }
    }

    fn upright_sequence(&self, s: &Src) -> Vec<char> {
        match integral_measure_tail(s, 0, s.len()) {
            None => self.upright_prefix(s, false),
            Some(mut d) => self.replace_at(s, &mut d),
        }
    }

    fn derivative_fractions(&self, s: &Src) -> Vec<char> {
        let mut result: Vec<char> = Vec::new();
        let mut index = 0;
        while index < s.len() {
            let Some(command) = ["\\dfrac", "\\tfrac", "\\frac"]
                .into_iter()
                .find(|c| starts_with(s, index, c))
            else {
                result.push(s[index]);
                index += 1;
                continue;
            };
            let after_command = index + command.chars().count();
            let first_open = skip_spacing(s, after_command);
            let Some((_, num_close)) = read_braced_span(s, first_open) else {
                result.push(s[index]);
                index += 1;
                continue;
            };
            let second_open = skip_spacing(s, num_close + 1);
            let Some((_, den_close)) = read_braced_span(s, second_open) else {
                result.push(s[index]);
                index += 1;
                continue;
            };
            let mut numerator = self
                .upright_leading_greek(&self.derivative_fractions(&s[first_open + 1..num_close]));
            let mut denominator = self
                .upright_leading_greek(&self.derivative_fractions(&s[second_open + 1..den_close]));
            if read_prefix(&numerator, true).is_some() && read_prefix(&denominator, false).is_some()
            {
                numerator = self.upright_prefix(&numerator, true);
                denominator = self.upright_sequence(&denominator);
            }
            result.extend(command.chars());
            result.extend_from_slice(&s[after_command..first_open]);
            result.push('{');
            result.extend(numerator);
            result.push('}');
            result.extend_from_slice(&s[num_close + 1..second_open]);
            result.push('{');
            result.extend(denominator);
            result.push('}');
            index = den_close + 1;
        }
        result
    }

    fn direct_quotients(&self, s: &Src) -> Vec<char> {
        let mut replacements: Vec<usize> = Vec::new();
        for index in 0..s.len() {
            if s[index] == '/' && (index == 0 || s[index - 1] != '\\') {
                let left_start = top_level_boundary_before(s, index);
                let right_end = top_level_boundary_after(s, index + 1);
                let left = read_prefix(&s[left_start..index], true);
                let right = read_prefix(&s[index + 1..right_end], false);
                if let (Some(l), Some(r)) = (left, right) {
                    if !l.already_upright {
                        replacements.push(left_start + l.d_index);
                    }
                    if !r.already_upright {
                        replacements.push(index + 1 + r.d_index);
                    }
                }
            }
        }
        if replacements.is_empty() {
            return s.to_vec();
        }
        replacements.dedup();
        self.replace_at(s, &mut replacements)
    }

    fn integrals(&self, s: &Src) -> Vec<char> {
        let mut replacements: Vec<usize> = Vec::new();
        let mut at = 0;
        while at < s.len() {
            if s[at] != '\\' {
                at += 1;
                continue;
            }
            let name = letters_after(s, at);
            if !is_integral(&name) {
                at += 1;
                continue;
            }
            let integral_end = at + 1 + name.chars().count();
            at = integral_end;
            let segment_end = top_level_boundary_after(s, integral_end);
            let (mut brace, mut fence) = (0usize, 0usize);
            for index in integral_end..segment_end {
                match s[index] {
                    '{' => brace += 1,
                    '}' => brace = brace.saturating_sub(1),
                    '(' | '[' => fence += 1,
                    ')' | ']' => fence = fence.saturating_sub(1),
                    'd' if brace == 0 && fence == 0 && !inside_command_name(s, index) => {
                        if let Some(tail) = integral_measure_tail(s, index, segment_end) {
                            replacements.extend(tail);
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        if replacements.is_empty() {
            return s.to_vec();
        }
        replacements.dedup();
        self.replace_at(s, &mut replacements)
    }
}

fn read_braced_command(s: &Src, start: usize) -> usize {
    let Some(open) = s[start..].iter().position(|&c| c == '{').map(|p| p + start) else {
        return start;
    };
    let mut depth = 0;
    for (index, &c) in s.iter().enumerate().skip(open) {
        if c == '{' {
            depth += 1;
        }
        if c == '}' {
            depth -= 1;
            if depth == 0 {
                return index + 1;
            }
        }
    }
    s.len()
}
