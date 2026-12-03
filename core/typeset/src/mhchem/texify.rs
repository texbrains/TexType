//! The writer: the parser's output as TeX source.

use super::{Error, Item, Node};

/// The TeX of `input`; the outermost call wraps it in braces (unless it holds a first-level escape like `&`).
pub(super) fn go(input: &[Item], inner: bool) -> Result<String, Error> {
    let mut res = String::new();
    let mut cee = false;
    // the node before a state of aggregation, past the space before it
    let mut previous: Option<&Node> = None;
    for item in input {
        match item {
            Item::Str(s) => res.push_str(s),
            Item::Node(n) => {
                res.push_str(&node(n, previous)?);
                if !matches!(n, Node::TexMath(p) if p == "\\,") {
                    previous = Some(n);
                }
                if matches!(n, Node::Plain { kind, .. } if kind == "1st-level escape") {
                    cee = true;
                }
            }
        }
    }
    if !inner && !cee && !res.is_empty() {
        res = format!("{{{res}}}");
    }
    Ok(res)
}

fn inner(input: &[Item]) -> Result<String, Error> {
    go(input, true)
}

/// A string starting with a sign, braced.
fn unsigned(s: String) -> String {
    if s.starts_with(['+', '-']) {
        format!("{{{s}}}")
    } else {
        s
    }
}

fn chemfive(n: &Node) -> Result<String, Error> {
    let Node::Chemfive {
        a,
        b,
        p,
        o,
        q,
        d,
        d_type,
    } = n
    else {
        return Err(Error("MhchemBugT"));
    };
    let (a, b, p, o, q, d) = (
        inner(a)?,
        inner(b)?,
        inner(p)?,
        inner(o)?,
        inner(q)?,
        inner(d)?,
    );
    let mut res = String::new();
    if !a.is_empty() {
        res += &unsigned(a);
        res += "\\,";
    }
    if !b.is_empty() || !p.is_empty() {
        // mhchem.sty v4: the prescripts right-aligned over a phantom of their width, then a mini space
        res += "\\hphantom{{}^{";
        res += &b;
        res += "}_{";
        res += &p;
        res += "}}";
        res += "{\\vphantom{X}}";
        res += "^{\\vtxcellap{\\vphantom{\\smash[t]{2}}";
        res += &b;
        res += "}}";
        if !p.is_empty() {
            res += "_{\\vtxcellap{\\vphantom{2}\\smash[t]{";
            res += &p;
            res += "}}}";
        }
        res += "\\vtxceminispace ";
    }
    if !o.is_empty() {
        res += &unsigned(o);
    }
    let sup = |res: &mut String| {
        *res += "^{";
        *res += &d;
        *res += "}";
    };
    let sub = |res: &mut String| {
        *res += "_{\\smash[t]{";
        *res += &q;
        *res += "}}";
    };
    match *d_type {
        Some("kv") => {
            if !d.is_empty() || !q.is_empty() {
                res += "{\\vphantom{X}}";
            }
            if !d.is_empty() {
                sup(&mut res);
            }
            if !q.is_empty() {
                sub(&mut res);
            }
        }
        Some("oxidation") => {
            if !d.is_empty() {
                res += "{\\vphantom{X}}";
                sup(&mut res);
            }
            if !q.is_empty() {
                res += "{\\vphantom{X}}";
                sub(&mut res);
            }
        }
        _ => {
            if !q.is_empty() {
                res += "{\\vphantom{X}}";
                sub(&mut res);
            }
            if !d.is_empty() {
                res += "{\\vphantom{X}}";
                sup(&mut res);
            }
        }
    }
    Ok(res)
}

fn mathchoice(c: &str) -> String {
    format!("\\mathchoice{{\\textstyle{c}}}{{{c}}}{{{c}}}{{{c}}}")
}

fn node(n: &Node, previous: Option<&Node>) -> Result<String, Error> {
    Ok(match n {
        Node::Chemfive { .. } => chemfive(n)?,
        Node::Rm(p1) | Node::RomanNumeral(p1) => format!("\\mathrm{{{p1}}}"),
        Node::Text(p1) => {
            if p1.contains(['^', '_']) {
                let p1 = p1.replacen(' ', "~", 1).replacen('-', "\\text{-}", 1);
                format!("\\mathrm{{{p1}}}")
            } else {
                format!("\\text{{{p1}}}")
            }
        }
        Node::StateOfAggregation(p1) => {
            // mhchem.sty v4: \hspace{0.2ex} before, none after an element with a script
            let scripted = matches!(previous, Some(Node::Chemfive { q, d, .. }) if !q.is_empty() || !d.is_empty());
            let space = if scripted { "" } else { "\\hspace{0.2ex}" };
            format!("{space}{}", inner(p1)?)
        }
        Node::StateOfAggregationSubscript(p1) => format!("\\mskip1mu {}", inner(p1)?),
        Node::Bond(kind) => bond(kind)?.to_string(),
        Node::Frac(p1, p2) => mathchoice(&format!("\\frac{{{p1}}}{{{p2}}}")),
        Node::TexMath(p1) => format!("{p1} "),
        Node::Two { kind, p1, p2 } => {
            let (p1, p2) = (inner(p1)?, inner(p2)?);
            match *kind {
                "pu-frac" => mathchoice(&format!("\\frac{{{p1}}}{{{p2}}}")),
                "frac-ce" => format!("\\frac{{{p1}}}{{{p2}}}"),
                "overset" => format!("\\overset{{{p1}}}{{{p2}}}"),
                "underset" => format!("\\underset{{{p1}}}{{{p2}}}"),
                "underbrace" => format!("\\underbrace{{{p1}}}_{{{p2}}}"),
                _ => return Err(Error("MhchemBugT")),
            }
        }
        Node::Color(color, p) => format!("{{\\color{{{color}}}{{{}}}}}", inner(p)?),
        Node::Color0(color) => format!("\\color{{{color}}}"),
        Node::Arrow { r, rd, rq } => {
            let (rd, rq) = (inner(rd)?, inner(rq)?);
            // mhchem.sty v4's arrows, set by the layout engine: 2em at least, lengthened by their labels
            let name = match r.as_str() {
                "->" | "\u{2192}" | "\u{27F6}" => "yields",
                "<-" => "yieldsLeft",
                "<->" => "mesomerism",
                "<-->" => "yieldsLeftRight",
                "<=>" | "\u{21CC}" => "equilibrium",
                "<=>>" => "equilibriumRight",
                "<<=>" => "equilibriumLeft",
                // the arrow pattern gives no other arrow
                _ => return Err(Error("MhchemBugT")),
            };
            format!(" {{}}\\vtxcearrow{{{name}}}{{{rd}}}{{{rq}}}{{}} ")
        }
        Node::Operator(kind) => operator(kind)?.to_string(),
        Node::Plain { kind, p1 } => plain(kind, p1.as_deref().unwrap_or("undefined"))?,
    })
}

fn plain(kind: &str, p1: &str) -> Result<String, Error> {
    Ok(match kind {
        "1st-level escape" => format!("{p1} "),
        "comma enumeration L" => format!("{{{p1}}}\\mkern6mu "),
        "comma enumeration M" => format!("{{{p1}}}\\mkern3mu "),
        "comma enumeration S" => format!("{{{p1}}}\\mkern1mu "),
        _ => match kind {
            "space" => " ",
            "entitySkip" | "pu-space-1" => "~",
            "pu-space-2" => "\\mkern3mu ",
            "1000 separator" => "\\mkern2mu ",
            "commaDecimal" => "{,}",
            "hyphen" => "\\text{-}",
            "addition compound" => "\\,{\\cdot}\\,",
            "electron dot" => "\\mkern1mu \\bullet\\mkern1mu ",
            "KV x" => "{\\times}",
            "prime" => "\\prime ",
            "cdot" => "\\cdot ",
            "tight cdot" => "\\mkern1mu{\\cdot}\\mkern1mu ",
            "times" => "\\times ",
            "circa" => "{\\sim}",
            "^" => "uparrow",
            "v" => "downarrow",
            "ellipsis" => "\\ldots ",
            "/" => "/",
            " / " => "\\,/\\,",
            _ => return Err(Error("MhchemBugT")),
        }
        .to_string(),
    })
}

fn bond(kind: &str) -> Result<&'static str, Error> {
    Ok(match kind {
        "-" | "1" => "{-}",
        "=" | "2" => "{=}",
        "#" | "3" => "{\\equiv}",
        "~" => "{\\tripledash}",
        "~-" => "{\\rlap{\\lower.1em{-}}\\raise.1em{\\tripledash}}",
        "~=" | "~--" => "{\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{\\tripledash}}-}",
        "-~-" => "{\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{-}}\\tripledash}",
        "..." => "{{\\cdot}{\\cdot}{\\cdot}}",
        "...." => "{{\\cdot}{\\cdot}{\\cdot}{\\cdot}}",
        "->" => "{\\rightarrow}",
        "<-" => "{\\leftarrow}",
        "<" => "{<}",
        ">" => "{>}",
        _ => return Err(Error("MhchemBugT")),
    })
}

fn operator(kind: &str) -> Result<&'static str, Error> {
    Ok(match kind {
        "+" => " {}+{} ",
        // mhchem.sty v4 in math
        "-" => " \\nobreak\\hspace{0.5ex}{-}\\hspace{0.5ex} ",
        "=" => " \\nobreak\\hspace{0.5ex}{=}\\hspace{0.5ex} ",
        "<" => " {}<{} ",
        ">" => " {}>{} ",
        "<<" => " {}\\ll{} ",
        ">>" => " {}\\gg{} ",
        "\\pm" => " {}\\pm{} ",
        "\\approx" | "$\\approx$" => " {}\\approx{} ",
        // mhchem.sty v4: \ensuremath{{}\mathop{\downarrow}{}}
        "v" | "(v)" => " {}\\mathop{\\downarrow}{} ",
        "^" | "(^)" => " {}\\mathop{\\uparrow}{} ",
        _ => return Err(Error("MhchemBugT")),
    })
}
