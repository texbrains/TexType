//! The state machines' transition tables, written as in the original: pattern names (`|` lists several), each with
//! the states it applies in (`|` lists several, `*` is every state) and the task to do. They are expanded into one
//! ordered list of (pattern, task) per state the way the original does it, keeping JavaScript's property order (keys
//! that look like integers come first).

use std::collections::HashMap;
use std::sync::OnceLock;

/// An action's option.
#[derive(Clone, Copy, Debug)]
pub(super) enum Opt {
    No,
    S(&'static str),
    N(u8),
    B(bool),
}

pub(super) struct Act {
    pub name: &'static str,
    pub opt: Opt,
}

pub(super) struct Task {
    pub act: &'static [Act],
    /// The next state; empty to stay.
    pub next: &'static str,
    /// Read the same input again.
    pub revisit: bool,
    /// Go on testing the following transitions.
    pub cont: bool,
}

const fn a(name: &'static str) -> Act {
    Act { name, opt: Opt::No }
}

const fn o(name: &'static str, opt: Opt) -> Act {
    Act { name, opt }
}

macro_rules! tk {
    ([$($act:expr),*]) => { tk!([$($act),*], "") };
    ([$($act:expr),*], $next:literal) => {
        Task { act: &[$($act),*], next: $next, revisit: false, cont: false }
    };
    ([$($act:expr),*], $next:literal, revisit) => {
        Task { act: &[$($act),*], next: $next, revisit: true, cont: false }
    };
    ([$($act:expr),*], $next:literal, revisit, cont) => {
        Task { act: &[$($act),*], next: $next, revisit: true, cont: true }
    };
}

type Table = &'static [(&'static str, &'static [(&'static str, Task)])];

const HYPHEN: Act = o("insert", Opt::S("hyphen"));
const BOND: Act = o("bond", Opt::S("-"));
const OUT1: Act = o("output", Opt::N(1));
const OUT2: Act = o("output", Opt::N(2));

const CE: Table = &[
    ("empty", &[("*", tk!([a("output")]))]),
    (
        "else",
        &[("0|1|2", tk!([a("beginsWithBond=false")], "", revisit, cont))],
    ),
    ("oxidation$", &[("0", tk!([a("oxidation-output")]))]),
    (
        "CMT",
        &[
            ("r", tk!([a("rdt=")], "rt")),
            ("rd", tk!([a("rqt=")], "rdt")),
        ],
    ),
    (
        "arrowUpDown",
        &[(
            "0|1|2|as",
            tk!([a("sb=false"), a("output"), a("operator")], "1"),
        )],
    ),
    (
        "uprightEntities",
        &[("0|1|2", tk!([a("o="), a("output")], "1"))],
    ),
    ("orbital", &[("0|1|2|3", tk!([a("o=")], "o"))]),
    (
        "->",
        &[
            ("0|1|2|3", tk!([a("r=")], "r")),
            ("a|as", tk!([a("output"), a("r=")], "r")),
            ("*", tk!([a("output"), a("r=")], "r")),
        ],
    ),
    (
        "+",
        &[
            ("o", tk!([a("d= kv")], "d")),
            ("d|D", tk!([a("d=")], "d")),
            ("q", tk!([a("d=")], "qd")),
            ("qd|qD", tk!([a("d=")], "qd")),
            ("dq", tk!([a("output"), a("d=")], "d")),
            ("3", tk!([a("sb=false"), a("output"), a("operator")], "0")),
        ],
    ),
    ("amount", &[("0|2", tk!([a("a=")], "a"))]),
    (
        "pm-operator",
        &[(
            "0|1|2|a|as",
            tk!(
                [a("sb=false"), a("output"), o("operator", Opt::S("\\pm"))],
                "0"
            ),
        )],
    ),
    (
        "operator",
        &[(
            "0|1|2|a|as",
            tk!([a("sb=false"), a("output"), a("operator")], "0"),
        )],
    ),
    (
        "-$",
        &[
            ("o|q", tk!([a("charge or bond"), a("output")], "qd")),
            ("d", tk!([a("d=")], "d")),
            ("D", tk!([a("output"), BOND], "3")),
            ("q", tk!([a("d=")], "qd")),
            ("qd", tk!([a("d=")], "qd")),
            ("qD|dq", tk!([a("output"), BOND], "3")),
        ],
    ),
    ("-9", &[("3|o", tk!([a("output"), HYPHEN], "3"))]),
    (
        "- orbital overlap",
        &[
            ("o", tk!([a("output"), HYPHEN], "2")),
            ("d", tk!([a("output"), HYPHEN], "2")),
        ],
    ),
    (
        "-",
        &[
            ("0|1|2", tk!([OUT1, a("beginsWithBond=true"), BOND], "3")),
            ("3", tk!([BOND])),
            ("a", tk!([a("output"), HYPHEN], "2")),
            ("as", tk!([OUT2, BOND], "3")),
            ("b", tk!([a("b=")])),
            ("o", tk!([o("- after o/d", Opt::B(false))], "2")),
            ("q", tk!([o("- after o/d", Opt::B(false))], "2")),
            ("d|qd|dq", tk!([o("- after o/d", Opt::B(true))], "2")),
            ("D|qD|p", tk!([a("output"), BOND], "3")),
        ],
    ),
    ("amount2", &[("1|3", tk!([a("a=")], "a"))]),
    (
        "letters",
        &[
            ("0|1|2|3|a|as|b|p|bp|o", tk!([a("o=")], "o")),
            ("q|dq", tk!([a("output"), a("o=")], "o")),
            ("d|D|qd|qD", tk!([a("o after d")], "o")),
        ],
    ),
    (
        "digits",
        &[
            ("o", tk!([a("q=")], "q")),
            ("d|D", tk!([a("q=")], "dq")),
            ("q", tk!([a("output"), a("o=")], "o")),
            ("a", tk!([a("o=")], "o")),
        ],
    ),
    ("space A", &[("b|p|bp", tk!([]))]),
    (
        "space",
        &[
            ("a", tk!([], "as")),
            ("0", tk!([a("sb=false")])),
            ("1|2", tk!([a("sb=true")])),
            ("r|rt|rd|rdt|rdq", tk!([a("output")], "0")),
            ("*", tk!([a("output"), a("sb=true")], "1")),
        ],
    ),
    (
        "1st-level escape",
        &[
            (
                "1|2",
                tk!([a("output"), o("insert+p1", Opt::S("1st-level escape"))]),
            ),
            (
                "*",
                tk!(
                    [a("output"), o("insert+p1", Opt::S("1st-level escape"))],
                    "0"
                ),
            ),
        ],
    ),
    (
        "[(...)]",
        &[
            ("r|rt", tk!([a("rd=")], "rd")),
            ("rd|rdt", tk!([a("rq=")], "rdq")),
        ],
    ),
    (
        "...",
        &[
            (
                "o|d|D|dq|qd|qD",
                tk!([a("output"), o("bond", Opt::S("..."))], "3"),
            ),
            ("*", tk!([OUT1, o("insert", Opt::S("ellipsis"))], "1")),
        ],
    ),
    (
        ". |* ",
        &[(
            "*",
            tk!([a("output"), o("insert", Opt::S("addition compound"))], "1"),
        )],
    ),
    (
        "state of aggregation $",
        &[(
            "*",
            tk!(
                [
                    a("state of aggregation space"),
                    a("output"),
                    a("state of aggregation")
                ],
                "1"
            ),
        )],
    ),
    (
        "{[(",
        &[
            (
                "a|as|o",
                tk!([a("o="), a("output"), a("parenthesisLevel++")], "2"),
            ),
            (
                "0|1|2|3",
                tk!([a("o="), a("output"), a("parenthesisLevel++")], "2"),
            ),
            (
                "*",
                tk!(
                    [a("output"), a("o="), a("output"), a("parenthesisLevel++")],
                    "2"
                ),
            ),
        ],
    ),
    (
        ")]}",
        &[
            (
                "0|1|2|3|b|p|bp|o",
                tk!([a("o="), a("parenthesisLevel--")], "o"),
            ),
            (
                "a|as|d|D|q|qd|qD|dq",
                tk!([a("output"), a("o="), a("parenthesisLevel--")], "o"),
            ),
        ],
    ),
    (", ", &[("*", tk!([a("output"), a("comma")], "0"))]),
    ("^_", &[("*", tk!([]))]),
    (
        "^{(...)}|^($...$)",
        &[
            ("0|1|2|a|as", tk!([a("b=")], "b")),
            ("p", tk!([a("b=")], "bp")),
            ("3|o", tk!([a("d= kv")], "D")),
            ("q", tk!([a("d=")], "qD")),
            ("d|D|qd|qD|dq", tk!([a("output"), a("d=")], "D")),
        ],
    ),
    (
        "^a|^\\x{}{}|^\\x{}|^\\x|'",
        &[
            ("0|1|2|a|as", tk!([a("b=")], "b")),
            ("p", tk!([a("b=")], "bp")),
            ("3|o", tk!([a("d= kv")], "d")),
            ("q", tk!([a("d=")], "qd")),
            ("d|qd|D|qD", tk!([a("d=")])),
            ("dq", tk!([a("output"), a("d=")], "d")),
        ],
    ),
    (
        "_{(state of aggregation)}$",
        &[("d|D|q|qd|qD|dq", tk!([a("output"), a("q=")], "q"))],
    ),
    (
        "_{(...)}|_($...$)|_9|_\\x{}{}|_\\x{}|_\\x",
        &[
            ("0|1|2|a|as", tk!([a("p=")], "p")),
            ("b", tk!([a("p=")], "bp")),
            ("3|o", tk!([a("q=")], "q")),
            ("d|D", tk!([a("q=")], "dq")),
            ("q|qd|qD|dq", tk!([a("output"), a("q=")], "q")),
        ],
    ),
    (
        "=<>",
        &[("0|1|2|3|a|as|o|q|d|D|qd|qD|dq", tk!([OUT2, a("bond")], "3"))],
    ),
    (
        "#",
        &[("0|1|2|3|a|as|o", tk!([OUT2, o("bond", Opt::S("#"))], "3"))],
    ),
    ("{}", &[("*", tk!([OUT1], "1"))]),
    (
        "{...}",
        &[
            ("0|1|2|3|a|as|b|p|bp", tk!([a("o=")], "o")),
            ("o|d|D|q|qd|qD|dq", tk!([a("output"), a("o=")], "o")),
        ],
    ),
    (
        "$...$",
        &[
            ("a", tk!([a("a=")])),
            ("0|1|2|3|as|b|p|bp|o", tk!([a("o=")], "o")),
            ("as|o", tk!([a("o=")])),
            ("q|d|D|qd|qD|dq", tk!([a("output"), a("o=")], "o")),
        ],
    ),
    ("\\bond{(...)}", &[("*", tk!([OUT2, a("bond")], "3"))]),
    (
        "\\frac{(...)}",
        &[("*", tk!([OUT1, a("frac-output")], "3"))],
    ),
    (
        "\\overset{(...)}",
        &[("*", tk!([OUT2, a("overset-output")], "3"))],
    ),
    (
        "\\underset{(...)}",
        &[("*", tk!([OUT2, a("underset-output")], "3"))],
    ),
    (
        "\\underbrace{(...)}",
        &[("*", tk!([OUT2, a("underbrace-output")], "3"))],
    ),
    (
        "\\color{(...)}{(...)}1|\\color(...){(...)}2",
        &[("*", tk!([OUT2, a("color-output")], "3"))],
    ),
    ("\\color{(...)}0", &[("*", tk!([OUT2, a("color0-output")]))]),
    ("\\ce{(...)}", &[("*", tk!([OUT2, a("ce")], "3"))]),
    ("\\,", &[("*", tk!([OUT1, a("copy")], "1"))]),
    (
        "\\x{}{}|\\x{}|\\x",
        &[
            ("0|1|2|3|a|as|b|p|bp|o|c0", tk!([a("o="), a("output")], "3")),
            ("*", tk!([a("output"), a("o="), a("output")], "3")),
        ],
    ),
    ("others", &[("*", tk!([OUT1, a("copy")], "3"))]),
    (
        "else2",
        &[
            ("a", tk!([a("a to o")], "o", revisit)),
            ("as", tk!([a("output"), a("sb=true")], "1", revisit)),
            ("r|rt|rd|rdt|rdq", tk!([a("output")], "0", revisit)),
            ("*", tk!([a("output"), a("copy")], "3")),
        ],
    ),
];

const A: Table = &[
    ("empty", &[("*", tk!([]))]),
    ("1/2$", &[("0", tk!([a("1/2")]))]),
    ("else", &[("0", tk!([], "1", revisit))]),
    ("$(...)$", &[("*", tk!([a("tex-math tight")], "1"))]),
    (",", &[("*", tk!([o("insert", Opt::S("commaDecimal"))]))]),
    ("else2", &[("*", tk!([a("copy")]))]),
];

const O: Table = &[
    ("empty", &[("*", tk!([]))]),
    ("1/2$", &[("0", tk!([a("1/2")]))]),
    ("else", &[("0", tk!([], "1", revisit))]),
    ("letters", &[("*", tk!([a("rm")]))]),
    ("\\ca", &[("*", tk!([o("insert", Opt::S("circa"))]))]),
    ("\\x{}{}|\\x{}|\\x", &[("*", tk!([a("copy")]))]),
    ("${(...)}$|$(...)$", &[("*", tk!([a("tex-math")]))]),
    ("{(...)}", &[("*", tk!([a("{text}")]))]),
    ("else2", &[("*", tk!([a("copy")]))]),
];

const TEXT: Table = &[
    ("empty", &[("*", tk!([a("output")]))]),
    ("{...}", &[("*", tk!([a("text=")]))]),
    ("${(...)}$|$(...)$", &[("*", tk!([a("tex-math")]))]),
    ("\\greek", &[("*", tk!([a("output"), a("rm")]))]),
    (
        "\\,|\\x{}{}|\\x{}|\\x",
        &[("*", tk!([a("output"), a("copy")]))],
    ),
    ("else", &[("*", tk!([a("text=")]))]),
];

const PQ: Table = &[
    ("empty", &[("*", tk!([]))]),
    (
        "state of aggregation $",
        &[("*", tk!([a("state of aggregation")]))],
    ),
    ("i$", &[("0", tk!([], "!f", revisit))]),
    ("(KV letters),", &[("0", tk!([a("rm")], "0"))]),
    ("formula$", &[("0", tk!([], "f", revisit))]),
    ("1/2$", &[("0", tk!([a("1/2")]))]),
    ("else", &[("0", tk!([], "!f", revisit))]),
    ("${(...)}$|$(...)$", &[("*", tk!([a("tex-math")]))]),
    ("{(...)}", &[("*", tk!([a("text")]))]),
    ("a-z", &[("f", tk!([a("tex-math")]))]),
    ("letters", &[("*", tk!([a("rm")]))]),
    ("-9.,9", &[("*", tk!([a("9,9")]))]),
    (
        ",",
        &[("*", tk!([o("insert+p1", Opt::S("comma enumeration S"))]))],
    ),
    (
        "\\color{(...)}{(...)}1|\\color(...){(...)}2",
        &[("*", tk!([a("color-output")]))],
    ),
    ("\\color{(...)}0", &[("*", tk!([a("color0-output")]))]),
    ("\\ce{(...)}", &[("*", tk!([a("ce")]))]),
    ("\\,|\\x{}{}|\\x{}|\\x", &[("*", tk!([a("copy")]))]),
    ("else2", &[("*", tk!([a("copy")]))]),
];

const BD: Table = &[
    ("empty", &[("*", tk!([]))]),
    ("x$", &[("0", tk!([], "!f", revisit))]),
    ("formula$", &[("0", tk!([], "f", revisit))]),
    ("else", &[("0", tk!([], "!f", revisit))]),
    ("-9.,9 no missing 0", &[("*", tk!([a("9,9")]))]),
    (".", &[("*", tk!([o("insert", Opt::S("electron dot"))]))]),
    ("a-z", &[("f", tk!([a("tex-math")]))]),
    ("x", &[("*", tk!([o("insert", Opt::S("KV x"))]))]),
    ("letters", &[("*", tk!([a("rm")]))]),
    ("'", &[("*", tk!([o("insert", Opt::S("prime"))]))]),
    ("${(...)}$|$(...)$", &[("*", tk!([a("tex-math")]))]),
    ("{(...)}", &[("*", tk!([a("text")]))]),
    (
        "\\color{(...)}{(...)}1|\\color(...){(...)}2",
        &[("*", tk!([a("color-output")]))],
    ),
    ("\\color{(...)}0", &[("*", tk!([a("color0-output")]))]),
    ("\\ce{(...)}", &[("*", tk!([a("ce")]))]),
    ("\\,|\\x{}{}|\\x{}|\\x", &[("*", tk!([a("copy")]))]),
    ("else2", &[("*", tk!([a("copy")]))]),
];

const OXIDATION: Table = &[
    ("empty", &[("*", tk!([]))]),
    ("roman numeral", &[("*", tk!([a("roman-numeral")]))]),
    ("${(...)}$|$(...)$", &[("*", tk!([a("tex-math")]))]),
    ("else", &[("*", tk!([a("copy")]))]),
];

const TEX_MATH: Table = &[
    ("empty", &[("*", tk!([a("output")]))]),
    ("\\ce{(...)}", &[("*", tk!([a("output"), a("ce")]))]),
    ("{...}|\\,|\\x{}{}|\\x{}|\\x", &[("*", tk!([a("o=")]))]),
    ("else", &[("*", tk!([a("o=")]))]),
];

const TEX_MATH_TIGHT: Table = &[
    ("empty", &[("*", tk!([a("output")]))]),
    ("\\ce{(...)}", &[("*", tk!([a("output"), a("ce")]))]),
    ("{...}|\\,|\\x{}{}|\\x{}|\\x", &[("*", tk!([a("o=")]))]),
    ("-|+", &[("*", tk!([a("tight operator")]))]),
    ("else", &[("*", tk!([a("o=")]))]),
];

const NINE_COMMA_NINE: Table = &[
    ("empty", &[("*", tk!([]))]),
    (",", &[("*", tk!([a("comma")]))]),
    ("else", &[("*", tk!([a("copy")]))]),
];

const PU: Table = &[
    ("empty", &[("*", tk!([a("output")]))]),
    ("space$", &[("*", tk!([a("output"), a("space")]))]),
    ("{[(|)]}", &[("0|a", tk!([a("copy")]))]),
    ("(-)(9)^(-9)", &[("0", tk!([a("number^")], "a"))]),
    ("(-)(9.,9)(e)(99)", &[("0", tk!([a("enumber")], "a"))]),
    ("space", &[("0|a", tk!([]))]),
    (
        "pm-operator",
        &[("0|a", tk!([o("operator", Opt::S("\\pm"))], "0"))],
    ),
    ("operator", &[("0|a", tk!([a("copy")], "0"))]),
    ("//", &[("d", tk!([a("o=")], "/"))]),
    ("/", &[("d", tk!([a("o=")], "/"))]),
    (
        "{...}|else",
        &[
            ("0|d", tk!([a("d=")], "d")),
            ("a", tk!([a("space"), a("d=")], "d")),
            ("/|q", tk!([a("q=")], "q")),
        ],
    ),
];

const PU_2: Table = &[
    ("empty", &[("*", tk!([a("output")]))]),
    ("*", &[("*", tk!([a("output"), a("cdot")], "0"))]),
    ("\\x", &[("*", tk!([a("rm=")]))]),
    ("space", &[("*", tk!([a("output"), a("space")], "0"))]),
    ("^{(...)}|^(-1)", &[("1", tk!([a("^(-1)")]))]),
    (
        "-9.,9",
        &[("0", tk!([a("rm=")], "0")), ("1", tk!([a("^(-1)")], "0"))],
    ),
    ("{...}|else", &[("*", tk!([a("rm=")], "1"))]),
];

const PU_9_9: Table = &[
    (
        "empty",
        &[("0", tk!([a("output-0")])), ("o", tk!([a("output-o")]))],
    ),
    (",", &[("0", tk!([a("output-0"), a("comma")], "o"))]),
    (".", &[("0", tk!([a("output-0"), a("copy")], "o"))]),
    ("else", &[("*", tk!([a("text=")]))]),
];

const MACHINES: [(&str, Table); 13] = [
    ("ce", CE),
    ("a", A),
    ("o", O),
    ("text", TEXT),
    ("pq", PQ),
    ("bd", BD),
    ("oxidation", OXIDATION),
    ("tex-math", TEX_MATH),
    ("tex-math tight", TEX_MATH_TIGHT),
    ("9,9", NINE_COMMA_NINE),
    ("pu", PU),
    ("pu-2", PU_2),
    ("pu-9,9", PU_9_9),
];

/// Per state, the (pattern, task) pairs to try in order.
pub(super) type Transitions = HashMap<&'static str, Vec<(&'static str, &'static Task)>>;

/// Where JavaScript puts an object key when iterating: integer-like keys first, in ascending order.
fn key_order(key: &str) -> (u8, u32) {
    match key.parse::<u32>() {
        Ok(n) if n.to_string() == key => (0, n),
        _ => (1, 0),
    }
}

fn build(table: Table) -> Transitions {
    let mut map: Transitions = HashMap::new();
    for (_, states) in table {
        for (keys, _) in states.iter() {
            for state in keys.split('|') {
                map.entry(state).or_default();
            }
        }
    }
    for (patterns, states) in table {
        let mut ordered: Vec<&(&str, Task)> = states.iter().collect();
        ordered.sort_by_key(|(keys, _)| key_order(keys));
        for (keys, task) in ordered {
            for state in keys.split('|') {
                for pattern in patterns.split('|') {
                    if state == "*" {
                        for list in map.values_mut() {
                            list.push((pattern, task));
                        }
                    } else if let Some(list) = map.get_mut(state) {
                        list.push((pattern, task));
                    }
                }
            }
        }
    }
    map
}

/// The expanded transitions of the machine called `name`, if there is one.
pub(super) fn transitions(name: &str) -> Option<&'static Transitions> {
    static ALL: OnceLock<HashMap<&'static str, Transitions>> = OnceLock::new();
    ALL.get_or_init(|| MACHINES.iter().map(|(n, t)| (*n, build(t))).collect())
        .get(name)
}
