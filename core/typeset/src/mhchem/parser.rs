//! The parser: runs a state machine over the input, doing the actions of the first matching transition at each
//! step, and collects their output (TeX strings and nodes for the writer).

use super::machines::{self, Act, Opt};
use super::patterns::{self, is_space, M};
use super::{Error, Item, Node};

/// The parser's string buffers (named as in the original: a amount, b and p left super- and subscript, o element,
/// q and d right sub- and superscript, r arrow with rd/rq its labels and rdt/rqt their kinds).
#[derive(Default)]
struct Buffer {
    a: Option<String>,
    b: Option<String>,
    p: Option<String>,
    o: Option<String>,
    q: Option<String>,
    d: Option<String>,
    d_type: Option<&'static str>,
    r: Option<String>,
    rdt: Option<String>,
    rd: Option<String>,
    rqt: Option<String>,
    rq: Option<String>,
    text: Option<String>,
    rm: Option<String>,
    /// A space before.
    sb: bool,
    begins_with_bond: bool,
    parenthesis_level: i32,
}

impl Buffer {
    /// Empties everything but the parenthesis level and the bond flag.
    fn clear_keep(&mut self) {
        *self = Buffer {
            begins_with_bond: self.begins_with_bond,
            parenthesis_level: self.parenthesis_level,
            ..Buffer::default()
        };
    }

    fn clear_all(&mut self) {
        *self = Buffer::default();
    }
}

/// An action's output: nothing, one item (an empty string counts as nothing) or a list.
enum Out {
    None,
    One(Item),
    Many(Vec<Item>),
}

fn push(output: &mut Vec<Item>, o: Out) {
    match o {
        Out::None => {}
        Out::One(Item::Str(s)) if s.is_empty() => {}
        Out::One(item) => output.push(item),
        Out::Many(items) => output.extend(items),
    }
}

/// A JavaScript truthiness test of a buffer string.
fn t(x: &Option<String>) -> bool {
    x.as_deref().is_some_and(|s| !s.is_empty())
}

fn append(x: &mut Option<String>, m: &str) {
    x.get_or_insert_with(String::new).push_str(m);
}

fn st(s: impl Into<String>) -> Item {
    Item::Str(s.into())
}

fn node(n: Node) -> Item {
    Item::Node(n)
}

fn plain(kind: &str) -> Item {
    node(Node::Plain {
        kind: kind.to_string(),
        p1: None,
    })
}

fn opt_str(opt: Opt) -> Option<&'static str> {
    match opt {
        Opt::S(s) if !s.is_empty() => Some(s),
        _ => None,
    }
}

/// Parses `input` with the machine called `machine`.
pub(super) fn go(input: Option<&str>, machine: &'static str) -> Result<Vec<Item>, Error> {
    let input = match input {
        Some(s) if !s.is_empty() => s,
        _ => return Ok(Vec::new()),
    };
    let mut input: String = input
        .chars()
        .map(|c| match c {
            '\n' => " ".to_string(),
            '\u{2212}' | '\u{2013}' | '\u{2014}' | '\u{2010}' => "-".to_string(),
            '\u{2026}' => "...".to_string(),
            c => c.to_string(),
        })
        .collect();
    let table = machines::transitions(machine).ok_or(Error("MhchemBugA"))?;
    let mut state: &'static str = "0";
    let mut buffer = Buffer::default();
    let mut output = Vec::new();
    let mut last_input: Option<String> = None;
    let mut watchdog = 10;
    loop {
        if last_input.as_deref() != Some(input.as_str()) {
            watchdog = 10;
            last_input = Some(input.clone());
        } else {
            watchdog -= 1;
        }
        let list = table
            .get(state)
            .or_else(|| table.get("*"))
            .ok_or(Error("TypeError"))?;
        for (pattern, task) in list {
            let Some((m, rest)) = patterns::match_(pattern, &input)? else {
                continue;
            };
            let rest = rest.to_string();
            for act in task.act {
                let o = action(machine, act, &mut buffer, &m)?;
                push(&mut output, o);
            }
            if !task.next.is_empty() {
                state = task.next;
            }
            if input.is_empty() {
                return Ok(output);
            }
            if !task.revisit {
                input = rest;
            }
            if !task.cont {
                break;
            }
        }
        if watchdog <= 0 {
            return Err(Error("MhchemBugU"));
        }
    }
}

fn go_m(m: &M, machine: &'static str) -> Result<Vec<Item>, Error> {
    go(Some(&m.js()), machine)
}

fn many(items: Vec<Item>) -> Out {
    Out::Many(items)
}

/// `[open, ...items, close]`
fn wrapped(open: &str, items: Vec<Item>, close: &str) -> Out {
    let mut v = vec![st(open)];
    v.extend(items);
    v.push(st(close));
    Out::Many(v)
}

fn action(machine: &'static str, act: &Act, buf: &mut Buffer, m: &M) -> Result<Out, Error> {
    let name = act.name;
    let opt = act.opt;
    let own = match machine {
        "ce" => ce_action(name, opt, buf, m)?,
        "text" if name == "output" => Some(text_output(buf)),
        "tex-math" | "tex-math tight" if name == "output" => Some(tex_math_output(buf)),
        "tex-math tight" if name == "tight operator" => {
            append(&mut buf.o, &format!("{{{}}}", m.js()));
            Some(Out::None)
        }
        "pq" | "bd" => match name {
            "state of aggregation" if machine == "pq" => Some(Out::One(node(
                Node::StateOfAggregationSubscript(go_m(m, "o")?),
            ))),
            "color-output" => {
                let inner = go(m.at(1).as_deref(), machine)?;
                Some(Out::One(node(Node::Color(
                    m.at(0).unwrap_or_default(),
                    inner,
                ))))
            }
            _ => None,
        },
        "oxidation" if name == "roman-numeral" => Some(Out::One(node(Node::RomanNumeral(m.js())))),
        "9,9" | "pu-9,9" if name == "comma" => Some(Out::One(plain("commaDecimal"))),
        "pu" => pu_action(name, opt, buf, m)?,
        "pu-2" => pu2_action(name, buf, m)?,
        "pu-9,9" => match name {
            "output-0" => Some(thousands_from_right(buf)),
            "output-o" => Some(thousands_from_left(buf)),
            _ => None,
        },
        _ => None,
    };
    match own {
        Some(o) => Ok(o),
        None => generic_action(name, opt, buf, m),
    }
}

/// The actions every machine has.
fn generic_action(name: &str, opt: Opt, buf: &mut Buffer, m: &M) -> Result<Out, Error> {
    let field = match name {
        "a=" => Some(&mut buf.a),
        "b=" => Some(&mut buf.b),
        "p=" => Some(&mut buf.p),
        "o=" => Some(&mut buf.o),
        "q=" => Some(&mut buf.q),
        "d=" => Some(&mut buf.d),
        "rm=" => Some(&mut buf.rm),
        "text=" => Some(&mut buf.text),
        _ => None,
    };
    if let Some(field) = field {
        append(field, &m.js());
        return Ok(Out::None);
    }
    Ok(match name {
        "insert" => Out::One(plain(opt_str(opt).unwrap_or(""))),
        "insert+p1" => {
            let kind = opt_str(opt).unwrap_or("").to_string();
            Out::One(node(Node::Plain {
                kind,
                p1: Some(m.js()),
            }))
        }
        "copy" => match m {
            M::S(s) => Out::One(st(s.as_str())),
            M::A(v) => many(
                v.iter()
                    .map(|x| st(x.clone().unwrap_or_default()))
                    .collect(),
            ),
        },
        "rm" => Out::One(node(Node::Rm(m.js()))),
        "text" => many(go_m(m, "text")?),
        "{text}" => wrapped("{", go_m(m, "text")?, "}"),
        "tex-math" => many(go_m(m, "tex-math")?),
        "tex-math tight" => many(go_m(m, "tex-math tight")?),
        "bond" => Out::One(node(Node::Bond(
            opt_str(opt).map_or_else(|| m.js(), str::to_string),
        ))),
        "color0-output" => Out::One(node(Node::Color0(
            m.at(0).unwrap_or_else(|| "undefined".to_string()),
        ))),
        "ce" => many(go_m(m, "ce")?),
        "1/2" => many(half(&m.js())?),
        "9,9" => many(go_m(m, "9,9")?),
        _ => return Err(Error("MhchemBugA")),
    })
}

/// 1/2, -n/2, 3/2$x$: a fraction and what follows it.
fn half(m: &str) -> Result<Vec<Item>, Error> {
    let mut ret = Vec::new();
    let mut m = m;
    if m.starts_with(['+', '-']) {
        ret.push(st(&m[..1]));
        m = &m[1..];
    }
    let re = re!(r"^([0-9]+|\$[a-z]\$|[a-z])/([0-9]+)(\$[a-z]\$|[a-z])?$");
    let n = re.captures(m).ok_or(Error("TypeError"))?;
    ret.push(node(Node::Frac(n[1].replace('$', ""), n[2].to_string())));
    if let Some(n3) = n.get(3).filter(|x| !x.as_str().is_empty()) {
        ret.push(node(Node::TexMath(n3.as_str().replace('$', ""))));
    }
    Ok(ret)
}

/// The main machine's own actions; None for the generic ones.
fn ce_action(name: &str, opt: Opt, buf: &mut Buffer, m: &M) -> Result<Option<Out>, Error> {
    let set = |x: &mut Option<String>| *x = Some(m.js());
    Ok(Some(match name {
        "output" => ce_output(buf, opt)?,
        "o after d" => {
            let ret = if buf
                .d
                .as_deref()
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()))
            {
                let tmp = buf.d.take();
                let ret = ce_output(buf, Opt::No)?;
                buf.b = tmp;
                ret
            } else {
                ce_output(buf, Opt::No)?
            };
            append(&mut buf.o, &m.js());
            ret
        }
        "d= kv" => {
            buf.d = Some(m.js());
            buf.d_type = Some("kv");
            Out::None
        }
        "charge or bond" => {
            if buf.begins_with_bond {
                let mut ret = Vec::new();
                push(&mut ret, ce_output(buf, Opt::No)?);
                ret.push(node(Node::Bond("-".to_string())));
                many(ret)
            } else {
                buf.d = Some(m.js());
                Out::None
            }
        }
        "- after o/d" => hyphen_after(buf, m, matches!(opt, Opt::B(true)))?,
        "a to o" => {
            buf.o = buf.a.take();
            Out::None
        }
        "sb=true" | "sb=false" => {
            buf.sb = name == "sb=true";
            Out::None
        }
        "beginsWithBond=true" | "beginsWithBond=false" => {
            buf.begins_with_bond = name == "beginsWithBond=true";
            Out::None
        }
        "parenthesisLevel++" => {
            buf.parenthesis_level += 1;
            Out::None
        }
        "parenthesisLevel--" => {
            buf.parenthesis_level -= 1;
            Out::None
        }
        "state of aggregation" => Out::One(node(Node::StateOfAggregation(go_m(m, "o")?))),
        "state of aggregation space" => {
            if buf.sb {
                Out::One(node(Node::TexMath("\\,".to_string())))
            } else {
                Out::None
            }
        }
        "comma" => {
            let m = m.js();
            let a = m.trim_end_matches(is_space);
            let kind = if a != m && buf.parenthesis_level == 0 {
                "comma enumeration L"
            } else {
                "comma enumeration M"
            };
            Out::One(node(Node::Plain {
                kind: kind.to_string(),
                p1: Some(a.to_string()),
            }))
        }
        "oxidation-output" => wrapped("{", go_m(m, "oxidation")?, "}"),
        "frac-output" | "overset-output" | "underset-output" | "underbrace-output" => {
            let p1 = go(m.at(0).as_deref(), "ce")?;
            let p2 = go(m.at(1).as_deref(), "ce")?;
            let kind = match name {
                "frac-output" => "frac-ce",
                "overset-output" => "overset",
                "underset-output" => "underset",
                _ => "underbrace",
            };
            Out::One(node(Node::Two { kind, p1, p2 }))
        }
        "color-output" => {
            let inner = go(m.at(1).as_deref(), "ce")?;
            Out::One(node(Node::Color(m.at(0).unwrap_or_default(), inner)))
        }
        "r=" => {
            set(&mut buf.r);
            Out::None
        }
        "rdt=" => {
            set(&mut buf.rdt);
            Out::None
        }
        "rd=" => {
            set(&mut buf.rd);
            Out::None
        }
        "rqt=" => {
            set(&mut buf.rqt);
            Out::None
        }
        "rq=" => {
            set(&mut buf.rq);
            Out::None
        }
        "operator" => Out::One(node(Node::Operator(
            opt_str(opt).map_or_else(|| m.js(), str::to_string),
        ))),
        _ => return Ok(None),
    }))
}

/// Writes out the buffered entity (or arrow). `entity_follows`: 1 = an entity follows, keep a space read before it;
/// 2 = also keep an amount as an amount.
fn ce_output(buf: &mut Buffer, entity_follows: Opt) -> Result<Out, Error> {
    let follows = match entity_follows {
        Opt::N(n) => n,
        _ => 0,
    };
    let ret = if !t(&buf.r) {
        let mut ret = Vec::new();
        let any = t(&buf.a) || t(&buf.b) || t(&buf.p) || t(&buf.o) || t(&buf.q) || t(&buf.d);
        if any || follows != 0 {
            if buf.sb {
                ret.push(plain("entitySkip"));
            }
            if !t(&buf.o) && !t(&buf.q) && !t(&buf.d) && !t(&buf.b) && !t(&buf.p) && follows != 2 {
                buf.o = buf.a.take();
            } else if !t(&buf.o) && !t(&buf.q) && !t(&buf.d) && (t(&buf.b) || t(&buf.p)) {
                buf.o = buf.a.take();
                buf.d = buf.b.take();
                buf.q = buf.p.take();
            } else if t(&buf.o)
                && buf.d_type == Some("kv")
                && patterns::match_("d-oxidation$", buf.d.as_deref().unwrap_or(""))?.is_some()
            {
                buf.d_type = Some("oxidation");
            } else if t(&buf.o) && buf.d_type == Some("kv") && !t(&buf.q) {
                buf.d_type = None;
            }
            let d_machine = if buf.d_type == Some("oxidation") {
                "oxidation"
            } else {
                "bd"
            };
            ret.push(node(Node::Chemfive {
                a: go(buf.a.as_deref(), "a")?,
                b: go(buf.b.as_deref(), "bd")?,
                p: go(buf.p.as_deref(), "pq")?,
                o: go(buf.o.as_deref(), "o")?,
                q: go(buf.q.as_deref(), "pq")?,
                d: go(buf.d.as_deref(), d_machine)?,
                d_type: buf.d_type,
            }));
        }
        many(ret)
    } else {
        let label = |kind: &Option<String>, text: &Option<String>| match kind.as_deref() {
            Some("M") => go(text.as_deref(), "tex-math"),
            Some("T") => Ok(vec![node(Node::Text(text.clone().unwrap_or_default()))]),
            _ => go(text.as_deref(), "ce"),
        };
        let rd = label(&buf.rdt, &buf.rd)?;
        let rq = label(&buf.rqt, &buf.rq)?;
        Out::One(node(Node::Arrow {
            r: buf.r.clone().unwrap_or_default(),
            rd,
            rq,
        }))
    };
    buf.clear_keep();
    Ok(ret)
}

/// A hyphen after an element (or its charge): a hyphen, part of a charge, or a bond.
fn hyphen_after(buf: &mut Buffer, m: &M, after_d: bool) -> Result<Out, Error> {
    let o = buf.o.clone().unwrap_or_default();
    let c1 = patterns::match_("orbital", &o)?;
    let c2 = patterns::match_("one lowercase greek letter $", &o)?.is_some();
    let c3 = patterns::match_("one lowercase latin letter $", &o)?.is_some();
    let c4 = patterns::match_("$one lowercase latin letter$ $", &o)?.is_some();
    let c1_whole = c1.as_ref().is_some_and(|(_, rest)| rest.is_empty());
    let hyphen_follows = m.js() == "-" && (c1_whole || c2 || c3 || c4);
    if hyphen_follows
        && !t(&buf.a)
        && !t(&buf.b)
        && !t(&buf.p)
        && !t(&buf.d)
        && !t(&buf.q)
        && c1.is_none()
        && c3
    {
        buf.o = Some(format!("${o}$"));
    }
    let mut ret = Vec::new();
    if hyphen_follows {
        push(&mut ret, ce_output(buf, Opt::No)?);
        ret.push(plain("hyphen"));
    } else {
        let digits = patterns::match_("digits", buf.d.as_deref().unwrap_or(""))?;
        if after_d && digits.is_some_and(|(_, rest)| rest.is_empty()) {
            append(&mut buf.d, &m.js());
            push(&mut ret, ce_output(buf, Opt::No)?);
        } else {
            push(&mut ret, ce_output(buf, Opt::No)?);
            ret.push(node(Node::Bond("-".to_string())));
        }
    }
    Ok(many(ret))
}

fn text_output(buf: &mut Buffer) -> Out {
    if !t(&buf.text) {
        return Out::None;
    }
    let ret = Node::Text(buf.text.take().unwrap_or_default());
    buf.clear_all();
    Out::One(node(ret))
}

fn tex_math_output(buf: &mut Buffer) -> Out {
    if !t(&buf.o) {
        return Out::None;
    }
    let ret = Node::TexMath(buf.o.take().unwrap_or_default());
    buf.clear_all();
    Out::One(node(ret))
}

/// The sign of a number: `\pm ` for +- and +/-.
fn sign(ret: &mut Vec<Item>, s: Option<&str>) {
    match s {
        Some("+-" | "+/-") => ret.push(st("\\pm ")),
        Some(s) if !s.is_empty() => ret.push(st(s)),
        _ => {}
    }
}

fn nonempty(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|s| !s.is_empty())
}

fn pu_action(name: &str, opt: Opt, buf: &mut Buffer, m: &M) -> Result<Option<Out>, Error> {
    Ok(Some(match name {
        "enumber" => {
            let g: Vec<Option<String>> = (0..6).map(|i| m.at(i)).collect();
            let mut ret = Vec::new();
            sign(&mut ret, g[0].as_deref());
            if let Some(n) = nonempty(&g[1]) {
                ret.extend(go(Some(n), "pu-9,9")?);
                if let Some(paren) = nonempty(&g[2]) {
                    if paren.contains([',', '.']) {
                        ret.extend(go(Some(paren), "pu-9,9")?);
                    } else {
                        ret.push(st(paren));
                    }
                }
                if nonempty(&g[3]).is_some() || nonempty(&g[4]).is_some() {
                    let cdot = g[3].as_deref() == Some("e") || g[4].as_deref() == Some("*");
                    ret.push(plain(if cdot { "cdot" } else { "times" }));
                }
            }
            if let Some(e) = nonempty(&g[5]) {
                ret.push(st(format!("10^{{{e}}}")));
            }
            many(ret)
        }
        "number^" => {
            let mut ret = Vec::new();
            sign(&mut ret, m.at(0).as_deref());
            ret.extend(go(m.at(1).as_deref(), "pu-9,9")?);
            ret.push(st(format!(
                "^{{{}}}",
                m.at(2).unwrap_or_else(|| "undefined".to_string())
            )));
            many(ret)
        }
        "operator" => Out::One(node(Node::Operator(
            opt_str(opt).map_or_else(|| m.js(), str::to_string),
        ))),
        "space" => Out::One(plain("pu-space-1")),
        "output" => pu_output(buf)?,
        _ => return Ok(None),
    }))
}

/// `{...}` around the whole string: its inside.
fn unbrace(x: &mut Option<String>) -> Result<(), Error> {
    if let Some((inner, rest)) = patterns::match_("{(...)}", x.as_deref().unwrap_or(""))? {
        if rest.is_empty() {
            *x = Some(inner.js());
        }
    }
    Ok(())
}

fn degrees(s: &str) -> String {
    let c = "{}^{\\circ}C";
    let f = "{}^{\\circ}F";
    s.replace("\u{B0}C", c)
        .replace("^oC", c)
        .replace("^{o}C", c)
        .replace("\u{B0}F", f)
        .replace("^oF", f)
        .replace("^{o}F", f)
}

fn pu_output(buf: &mut Buffer) -> Result<Out, Error> {
    unbrace(&mut buf.d)?;
    unbrace(&mut buf.q)?;
    if t(&buf.d) {
        buf.d = buf.d.as_deref().map(degrees);
    }
    let ret = if t(&buf.q) {
        buf.q = buf.q.as_deref().map(degrees);
        let d = go(buf.d.as_deref(), "pu")?;
        let q = go(buf.q.as_deref(), "pu")?;
        if buf.o.as_deref() == Some("//") {
            Out::One(node(Node::Two {
                kind: "pu-frac",
                p1: d,
                p2: q,
            }))
        } else {
            let wide = d.len() > 1 || q.len() > 1;
            let mut ret = d;
            ret.push(plain(if wide { " / " } else { "/" }));
            ret.extend(q);
            many(ret)
        }
    } else {
        many(go(buf.d.as_deref(), "pu-2")?)
    };
    buf.clear_all();
    Ok(ret)
}

fn pu2_action(name: &str, buf: &mut Buffer, m: &M) -> Result<Option<Out>, Error> {
    Ok(Some(match name {
        "cdot" => Out::One(plain("tight cdot")),
        "^(-1)" => {
            let rm = buf.rm.take().unwrap_or_else(|| "undefined".to_string());
            buf.rm = Some(format!("{rm}^{{{}}}", m.js()));
            Out::None
        }
        "space" => Out::One(plain("pu-space-2")),
        "output" => {
            let mut ret = Out::Many(Vec::new());
            if t(&buf.rm) {
                let rm = buf.rm.clone().unwrap_or_default();
                ret = match patterns::match_("{(...)}", &rm)? {
                    Some((inner, "")) => many(go_m(&inner, "pu")?),
                    _ => Out::One(node(Node::Rm(rm))),
                };
            }
            buf.clear_all();
            ret
        }
        _ => return Ok(None),
    }))
}

/// Digits in groups of three from the right (the integer part), thin spaces between, if more than four.
fn thousands_from_right(buf: &mut Buffer) -> Out {
    let text: Vec<char> = buf.text.take().unwrap_or_default().chars().collect();
    let sub = |i: usize, n: usize| {
        text[i.min(text.len())..(i + n).min(text.len())]
            .iter()
            .collect::<String>()
    };
    let mut ret = Vec::new();
    if text.len() > 4 {
        let mut a = text.len() % 3;
        if a == 0 {
            a = 3;
        }
        let mut i = text.len() as isize - 3;
        while i > 0 {
            ret.push(st(sub(i as usize, 3)));
            ret.push(plain("1000 separator"));
            i -= 3;
        }
        ret.push(st(sub(0, a)));
        ret.reverse();
    } else {
        ret.push(st(text.iter().collect::<String>()));
    }
    buf.clear_all();
    many(ret)
}

/// Digits in groups of three from the left (the fraction part), if more than four.
fn thousands_from_left(buf: &mut Buffer) -> Out {
    let text: Vec<char> = buf.text.take().unwrap_or_default().chars().collect();
    let sub = |i: usize, n: usize| {
        text[i.min(text.len())..(i + n).min(text.len())]
            .iter()
            .collect::<String>()
    };
    let mut ret = Vec::new();
    if text.len() > 4 {
        let a = text.len() - 3;
        let mut i = 0;
        while i < a {
            ret.push(st(sub(i, 3)));
            ret.push(plain("1000 separator"));
            i += 3;
        }
        ret.push(st(sub(i, text.len())));
    } else {
        ret.push(st(text.iter().collect::<String>()));
    }
    buf.clear_all();
    many(ret)
}
