//! One atom at a time: the dispatch by atom type, script attachment (tex.web 1176), braced fields (tex.web 1186),
//! and the constructs identified by their command. Ported from ui/kernel/src/layout/adapter-atoms.ts.

use super::tables::{self, smart_dots, Ctx, PT, RIGHT_DELIM_TOKENS};
use super::{noad_item, style_item, tg, Adapter};
use crate::noads::{
    mlist_field, new_noad, Field, MItem, Noad, ACCENT_NOAD, BIN_NOAD, CLOSE_NOAD, DISPLAY_STYLE,
    EMPTY, INNER_NOAD, LEFT_NOAD, LIMITS, MATH_CHAR, NO_LIMITS, OPEN_NOAD, OP_NOAD, ORD_NOAD,
    OVER_NOAD, PUNCT_NOAD, REL_NOAD, SCRIPT_SCRIPT_STYLE, SCRIPT_STYLE, TEXT_STYLE, UNDER_NOAD,
};
use crate::nodes::{new_null_box, GlueNode, GlueSpec, KernNode, Node, Tag, EXPLICIT, NORMAL};
use crate::parse::atom::AtomKind;
use crate::parse::types::{Branch, Limits};
use crate::parse::{AtomId, AtomType, BranchName};

/// The noad subtype of an explicit \limits / \nolimits.
fn limits_subtype(placement: Option<Limits>) -> u8 {
    match placement {
        Some(Limits::OverUnder) => LIMITS,
        Some(Limits::Adjacent) => NO_LIMITS,
        _ => NORMAL,
    }
}

impl<'a> Adapter<'a> {
    fn has_scripts(&self, a: AtomId) -> bool {
        self.branch(a, BranchName::Superscript).is_some()
            || self.branch(a, BranchName::Subscript).is_some()
    }

    /// Convert one atom, appending to `out` (scripts attach TeX-style).
    pub fn atom(&self, a: AtomId, ctx: Ctx, out: &mut Vec<MItem>) {
        if self.command_atom(a, ctx, out) {
            if self.has_scripts(a) {
                self.attach_scripts(out, a, ctx, false);
            }
            return;
        }
        let tag = tg(a);
        match self.ty(a) {
            Some(AtomType::First) => return,
            Some(AtomType::Space) => out.extend(self.control_space(a)),
            Some(AtomType::Macro) => {
                let mut items = self.macro_(a, ctx);
                // \limits / \nolimits typed after a macro that ends in an operator (a custom symbol), as after \int
                let at = self.at(a);
                if at.explicit_subsup_placement {
                    if let Some(MItem::Noad(last)) = items.last_mut() {
                        if last.kind == OP_NOAD {
                            last.subtype = limits_subtype(at.subsup_placement);
                        }
                    }
                }
                out.extend(items);
            }
            Some(AtomType::MacroArgument) => out.extend(self.list(self.body(a), ctx)),
            Some(AtomType::Subsup) => {
                self.attach_scripts(out, a, ctx, true);
                return;
            }
            Some(AtomType::Group) => {
                if ctx.bold && !ctx.boldmath {
                    let n = self.bm_box(a, ctx, &|c| {
                        vec![noad_item(self.group_noad(self.list(self.body(a), c), tag))]
                    });
                    out.push(noad_item(n));
                } else {
                    out.push(noad_item(
                        self.group_noad(self.list(self.body(a), ctx), tag),
                    ));
                }
            }
            Some(AtomType::Genfrac) => {
                // bm: \frac is a brace group ({\begingroup#1\endgroup\over#2})
                if ctx.bold && !ctx.boldmath {
                    out.push(noad_item(self.bm_box(a, ctx, &|c| self.genfrac(a, c))));
                } else {
                    out.extend(self.genfrac(a, ctx));
                }
            }
            Some(AtomType::Surd) => out.extend(self.surd(a, ctx)),
            Some(AtomType::Accent) => out.push(noad_item(self.accent(a, ctx))),
            Some(AtomType::LeftRight) => out.extend(self.left_right_or_fence(a, ctx)),
            // \middle inside \left...\right
            Some(AtomType::Delim) => out.push(noad_item(self.middle(a))),
            Some(AtomType::SizedDelim) => out.push(noad_item(self.sized_delim(a))),
            Some(AtomType::ExtensibleSymbol) | Some(AtomType::Operator) => {
                out.extend(self.operator(a, ctx))
            }
            Some(AtomType::Error) => {
                // a LaTeX command the kernel does not know (\idotsint ...): as LaTeX defines it
                let c = self.cmd(a);
                if !c.is_empty() && self.knows_command(c) {
                    out.extend(self.operator(a, ctx));
                } else {
                    out.extend(self.fallback(a, ctx));
                }
            }
            Some(AtomType::Spacing) => out.extend(self.spacing(a, ctx)),
            Some(AtomType::Placeholder) => out.push(self.placeholder(a, ctx)),
            Some(AtomType::Phantom) => out.extend(self.phantom(a, ctx)),
            Some(AtomType::Box) => out.extend(self.box_atom(a, ctx)),
            Some(AtomType::Enclose) => out.extend(self.enclose(a, ctx)),
            Some(AtomType::Overunder) => out.extend(self.over_under(a, ctx)),
            Some(AtomType::Overlap) => out.extend(self.overlap(a, ctx)),
            Some(AtomType::Array) => out.extend(self.array_env(a, ctx)),
            Some(
                AtomType::Mord
                | AtomType::Mbin
                | AtomType::Mrel
                | AtomType::Mopen
                | AtomType::Mclose
                | AtomType::Mpunct
                | AtomType::Minner
                | AtomType::Mop,
            ) => out.extend(self.symbol(a, ctx)),
            Some(AtomType::Text) => {
                // \renewcommand{\arraystretch}{1.5}, \setlength{\arraycolsep}{2pt} ...: kept as an invisible atom
                let at = self.at(a);
                let setting = at.value.as_deref().unwrap_or("").is_empty()
                    && at
                        .verbatim_latex
                        .as_deref()
                        .is_some_and(|v| self.array_setting(v));
                if !setting {
                    out.extend(self.fallback(a, ctx));
                }
            }
            Some(AtomType::Composition) => {
                // text an input method is composing: all of it, as typed
                if self.value(a).is_some_and(|v| !v.is_empty()) {
                    out.extend(self.unknown_symbol(a, ctx, ORD_NOAD));
                }
            }
            _ => out.extend(self.fallback(a, ctx)),
        }
        // Scripts carried by the atom itself (operators, groups, ...)
        if self.has_scripts(a) {
            self.attach_scripts(out, a, ctx, false);
        }
    }

    /// tex.web 1176: attach scripts to the last noad or a new empty one.
    pub fn attach_scripts(&self, out: &mut Vec<MItem>, a: AtomId, ctx: Ctx, from_subsup: bool) {
        // TeX reads them in source order; the serializer emits _ then ^.
        for (sup, name) in [
            (false, BranchName::Subscript),
            (true, BranchName::Superscript),
        ] {
            let Some(atoms) = self.branch(a, name) else {
                continue;
            };
            let allowed = matches!(out.last(), Some(MItem::Noad(n)) if n.kind >= ORD_NOAD && n.kind < LEFT_NOAD
                && (if sup { n.sup.math_type } else { n.sub.math_type }) == EMPTY);
            if !allowed {
                out.push(noad_item(new_noad(ORD_NOAD, tg(a))));
            }
            let f = self.field(Some(atoms), ctx);
            if let Some(MItem::Noad(last)) = out.last_mut() {
                if sup {
                    last.sup = f;
                } else {
                    last.sub = f;
                }
                if from_subsup {
                    last.script_tag = tg(a);
                }
            }
        }
    }

    /// A braced field (tex.web 1186): a single plain ord noad is replaced by its nucleus; otherwise the field is a
    /// sub-mlist (possibly empty).
    pub fn field(&self, atoms: Option<&[AtomId]>, ctx: Ctx) -> Field {
        let mut f = self.simplify(self.list(atoms, ctx));
        if let Some(first) = atoms
            .and_then(|x| x.first())
            .filter(|&&x| self.is(x, AtomType::First))
        {
            f.first = tg(*first);
        }
        f
    }

    /// A branch as a sub-mlist field as it stands (a fraction's parts), knowing its branch start.
    pub fn list_field(&self, atoms: Option<&[AtomId]>, list: Vec<MItem>) -> Field {
        let mut f = mlist_field(list);
        if let Some(first) = atoms
            .and_then(|x| x.first())
            .filter(|&&x| self.is(x, AtomType::First))
        {
            f.first = tg(*first);
        }
        f
    }

    pub fn simplify(&self, mut list: Vec<MItem>) -> Field {
        if list.len() == 1 {
            if let MItem::Noad(p) = &list[0] {
                if p.kind == ORD_NOAD && p.sub.math_type == EMPTY && p.sup.math_type == EMPTY {
                    let Some(MItem::Noad(p)) = list.pop() else {
                        unreachable!()
                    };
                    let mut f = p.nucleus;
                    if f.math_type == MATH_CHAR && f.tag.is_none() {
                        f.tag = p.tag;
                    }
                    return f;
                }
            }
        }
        mlist_field(list)
    }

    /// A group `{...}` in a list: an ord noad (or the accent noad it contains).
    pub fn group_noad(&self, mut list: Vec<MItem>, tag: Tag) -> Noad {
        if list.len() == 1 && matches!(&list[0], MItem::Noad(n) if n.kind == ACCENT_NOAD) {
            let Some(MItem::Noad(n)) = list.pop() else {
                unreachable!()
            };
            return *n;
        }
        let mut n = new_noad(ORD_NOAD, tag);
        n.nucleus = self.simplify(list);
        n
    }

    /// Constructs identified by their command rather than their atom type. Returns true if handled.
    pub fn command_atom(&self, a: AtomId, ctx: Ctx, out: &mut Vec<MItem>) -> bool {
        let cmd = self.cmd(a);
        let tag = tg(a);
        let body = self.body(a);
        let style = match cmd {
            "\\displaystyle" => Some(DISPLAY_STYLE),
            "\\textstyle" => Some(TEXT_STYLE),
            "\\scriptstyle" => Some(SCRIPT_STYLE),
            "\\scriptscriptstyle" => Some(SCRIPT_SCRIPT_STYLE),
            _ => None,
        };
        if let (Some(style), Some(body)) = (style, body) {
            // A style declaration: affects the rest of the current list (no group).
            out.push(style_item(style, tag));
            out.extend(self.list(Some(body), ctx));
            return true;
        }
        if (cmd == "\\overline" || cmd == "\\underline") && body.is_some() {
            let mut n = new_noad(
                if cmd == "\\overline" {
                    OVER_NOAD
                } else {
                    UNDER_NOAD
                },
                tag,
            );
            n.nucleus = self.field(body, ctx);
            out.push(noad_item(n));
            return true;
        }
        let class = match cmd {
            "\\mathord" => Some(ORD_NOAD),
            "\\mathop" => Some(OP_NOAD),
            "\\mathbin" => Some(BIN_NOAD),
            "\\mathrel" => Some(REL_NOAD),
            "\\mathopen" => Some(OPEN_NOAD),
            "\\mathclose" => Some(CLOSE_NOAD),
            "\\mathpunct" => Some(PUNCT_NOAD),
            "\\mathinner" => Some(INNER_NOAD),
            _ => None,
        };
        if let (Some(class), Some(_)) = (class, body) {
            // \mathbin{...} etc.: a noad of that class with a braced nucleus
            let mut n = new_noad(class, tag);
            n.nucleus = self.field(body, ctx);
            let at = self.at(a);
            if cmd == "\\mathop" && at.explicit_subsup_placement {
                n.subtype = limits_subtype(at.subsup_placement);
            }
            // (custom symbols drawn on a large operator: none are active, so no italic correction is looked up)
            out.push(noad_item(n));
            return true;
        }
        if cmd == "\\not" && body.is_some() {
            let inner: Vec<AtomId> = self
                .visible(body)
                .into_iter()
                .filter(|&x| !self.is(x, AtomType::Overlap))
                .collect();
            if inner.len() == 1 {
                if let Some(sign) = self.exam_zh_sign(inner[0], true) {
                    out.push(noad_item(sign));
                    return true;
                }
            }
            if self.meaning("\\n@tch@r").is_some() {
                // newtxmath: \not\foo is \notfoo or \nfoo when defined (\not= \ne, \not< \nless, \not> \ngtr),
                // else \n@tch@r\foo
                let name = if inner.len() == 1 {
                    let x = self.at(inner[0]);
                    Some(x.command.clone())
                        .filter(|c| !c.is_empty())
                        .or_else(|| x.value.clone())
                } else {
                    None
                };
                let target = name.as_deref().and_then(|name| match name {
                    "=" => Some("\\ne".to_string()),
                    "<" => Some("\\nless".to_string()),
                    ">" => Some("\\ngtr".to_string()),
                    _ => {
                        let bare = name.strip_prefix('\\').unwrap_or(name);
                        [format!("\\not{bare}"), format!("\\n{bare}")]
                            .into_iter()
                            .find(|c| self.meaning(c).is_some())
                    }
                });
                if let Some(target) = target {
                    if let Some(mc) = self.math_code_of(&target, ctx) {
                        out.push(self.math_char(mc, ctx, tag));
                        return true;
                    }
                    if let Some(tpl) = self.template(&target, tag) {
                        out.extend(tpl);
                        return true;
                    }
                }
                let code = self.math_code_of("\\n@tch@r", ctx).unwrap_or(0x3236);
                out.push(self.math_char(code, ctx, tag));
                for b in inner {
                    self.atom(b, ctx, out);
                }
                return true;
            }
            // \not = \mathchar"3236 followed by the negated symbol
            let code = self.math_code_of("\\not", ctx).unwrap_or(0x3236);
            out.push(self.math_char(code, ctx, tag));
            for &b in body.unwrap_or(&[]) {
                if !self.is(b, AtomType::Overlap) {
                    self.atom(b, ctx, out);
                }
            }
            return true;
        }
        if cmd == "\\operatorname" || cmd == "\\operatorname*" {
            let at = self.at(a);
            let star = cmd == "\\operatorname*"
                || (at.subsup_placement == Some(Limits::OverUnder) && at.explicit_subsup_placement);
            out.push(noad_item(self.operator_name(a, ctx, star)));
            return true;
        }
        let annotation = [
            "\\class",
            "\\htmlClass",
            "\\cssId",
            "\\htmlId",
            "\\htmlData",
            "\\style",
            "\\htmlStyle",
            "\\href",
        ];
        if annotation.contains(&cmd) && body.is_some() {
            // HTML annotations: the content takes part in the list as if it were not wrapped
            out.extend(self.list(body, ctx));
            return true;
        }
        if cmd == "\\rule" {
            out.push(noad_item(self.box_noad(self.rule_box(a), tag)));
            return true;
        }
        if cmd == "\\label" || cmd == "\\notag" || cmd == "\\nonumber" {
            // they draw nothing (an empty glue keeps the atom's place for the caret)
            out.push(MItem::Node(self.hskip(0, a)));
            return true;
        }
        if tables::is_tag_atom(self.tree, a) {
            // a tag where no display line takes it (LaTeX: "\tag not allowed here"): after a \quad
            out.push(MItem::Node(self.hskip(self.text_roman().param(6), a)));
            out.push(noad_item(self.box_noad(self.tag_box(a, ctx), tag)));
            return true;
        }
        if tables::is_intertext_atom(self.tree, a) {
            // an \intertext outside an alignment: its text in line
            out.push(noad_item(
                self.box_noad(self.text_mode_box(body, ctx, tag), tag),
            ));
            return true;
        }
        if smart_dots(cmd).is_some() {
            out.extend(self.smart_dots(a, cmd));
            return true;
        }
        if cmd == "\\mbox" && body.is_some() {
            // latex.ltx \mbox#1 = \leavevmode\hbox{#1}: text at the document size in every style
            out.push(noad_item(
                self.box_noad(self.text_mode_box(body, ctx, tag), tag),
            ));
            return true;
        }
        if self.package_command(a, ctx, out) {
            return true;
        }
        let primes = match cmd {
            "\\doubleprime" => 2,
            "\\tripleprime" => 3,
            "\\qprime" => 4,
            _ => 0,
        };
        if primes > 0 {
            for _ in 0..primes {
                out.push(self.math_char(0x0230, ctx, tag));
            }
            return true;
        }
        false
    }

    /// amsmath's dots, which look at the token after them (\dots chooses \dotsc before a comma, \dotsb before a
    /// binary operator or relation, \dotsi before \DOTSI, else \dotso@; \extrap@, \extra@ add \, before
    /// punctuation or a closing delimiter).
    pub fn smart_dots(&self, a: AtomId, cmd: &str) -> Vec<MItem> {
        let next = self.next_token(a);
        let meaning = if next.starts_with('\\') {
            let m = self.meaning(&next).unwrap_or("");
            m.strip_prefix("\\long ").unwrap_or(m).to_string()
        } else {
            String::new()
        };
        let body = meaning.strip_prefix("macro:->");
        let extra = RIGHT_DELIM_TOKENS.contains(&next.as_str())
            || next == "$"
            || body.is_some_and(|b| b.starts_with("\\DOTSX"));
        let mut kind = 'l';
        let mut thin = false;
        let mut which = smart_dots(cmd).unwrap_or("dots");
        if which == "dots" {
            let cls = meaning
                .strip_prefix("\\mathchar\"")
                .filter(|h| {
                    !h.is_empty()
                        && h.chars()
                            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase())
                })
                .and_then(|h| i64::from_str_radix(h, 16).ok())
                .map_or(-1, |v| v / 4096);
            let binrel = body.is_some_and(|b| {
                b.starts_with("\\not")
                    || b.starts_with("\\DOTSB")
                    || ["\\mathbin", "\\mathrel"].iter().any(|p| {
                        b.strip_prefix(p).is_some_and(|r| {
                            !r.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                        })
                    })
            });
            which = if next == "," {
                "dotsc"
            } else if next == "\\not"
                || (next.chars().count() == 1 && "+=<>-*:".contains(next.as_str()))
                || cls == 2
                || cls == 3
                || binrel
            {
                "dotsb@"
            } else if body.is_some_and(|b| b.starts_with("\\DOTSI")) {
                "dotsi"
            } else {
                "dotso@"
            };
        }
        match which {
            "dotsb@" => kind = 'c',
            "dotsi" => kind = 'i',
            "dotso@" => thin = extra,
            "dotsc" => thin = next == ";" || next == "." || extra,
            _ => {
                // \extrap@: \cdots (\dotsb, \dotsm) and \dotso
                kind = if which == "cdots" { 'c' } else { 'l' };
                thin = next == "," || next == ";" || next == "." || extra;
            }
        }
        let key = match kind {
            'l' => "\\ldots",
            'c' => "\\cdots",
            _ => "\\dotsi",
        };
        let mut items = self.template(key, tg(a)).unwrap_or_default();
        if thin {
            items.extend(self.template("\\,", tg(a)).unwrap_or_default());
        }
        items
    }

    /// The atom after `a` in its branch (the kernel's rightSibling; none for an atom of an array cell, whose
    /// branch the kernel does not name).
    pub fn right_sibling(&self, a: AtomId) -> Option<AtomId> {
        let at = self.at(a);
        let Some(Branch::Named(name)) = at.parent_branch else {
            return None;
        };
        let siblings = self.branch(at.parent?, name)?;
        let i = siblings.iter().position(|&x| x == a);
        match i {
            Some(i) => siblings.get(i + 1).copied(),
            // indexOf -1: the first atom of the branch
            None => siblings.first().copied(),
        }
    }

    /// The token TeX meets after an atom: "$" at the end of the formula, "}" at the end of another group.
    pub fn next_token(&self, a: AtomId) -> String {
        let nonempty = |n: BranchName| self.branch(a, n).is_some_and(|b| !b.is_empty());
        if nonempty(BranchName::Superscript) || nonempty(BranchName::Subscript) {
            return "^".into();
        }
        let Some(next) = self.right_sibling(a) else {
            let parent = self.parent(a);
            if parent.is_some_and(|p| self.is(p, AtomType::Root)) {
                return "$".into();
            }
            if parent.is_some_and(|p| self.is(p, AtomType::LeftRight))
                && self.at(a).parent_branch == Some(Branch::Named(BranchName::Body))
            {
                return "\\right".into();
            }
            return "}".into();
        };
        if self.is(next, AtomType::Subsup) {
            let sup = self
                .branch(next, BranchName::Superscript)
                .is_some_and(|b| !b.is_empty());
            return if sup { "^" } else { "_" }.into();
        }
        let n = self.at(next);
        if !n.command.is_empty() {
            n.command.clone()
        } else {
            n.value.clone().unwrap_or_default()
        }
    }

    /// The class name of a \class / \htmlClass atom.
    pub fn class_of(&self, a: AtomId) -> Option<&'a str> {
        let args = self.at(a).args.as_ref()?;
        match args.first()? {
            Some(crate::parse::Argument::String(s)) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    /// Control space "\ ": inter-word glue of the current text font.
    pub fn control_space(&self, a: AtomId) -> Vec<MItem> {
        let f = self.text_roman();
        let spec = GlueSpec {
            width: f.param(2),
            stretch: f.param(3),
            stretch_order: 0,
            shrink: f.param(4),
            shrink_order: 0,
        };
        vec![MItem::Node(Node::Glue(GlueNode {
            spec,
            subtype: NORMAL,
            leader: None,
            tag: tg(a),
        }))]
    }

    /// Macro atoms: LaTeX's own definition when it has one, else the expansion.
    pub fn macro_(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let cmd = self.cmd(a);
        let tag = tg(a);
        if cmd == "\\pmod" || cmd == "\\pod" {
            return self.pmod(a, ctx, cmd == "\\pmod");
        }
        if cmd == "\\mod" {
            return self.mod_(a, ctx);
        }
        if cmd == "\\sideset" {
            if let Some(items) = self.sideset(a, ctx) {
                return items;
            }
        }
        if cmd == "\\vcentcolon" {
            // mathtools \mathrel{\mathop\ordinarycolon}: the character itself is the operator's nucleus
            let mut op = new_noad(OP_NOAD, tag);
            let code = self.math_code_of(":", ctx).unwrap_or(0x303a);
            if let MItem::Noad(n) = self.math_char(code, ctx, tag) {
                op.nucleus = n.nucleus;
            }
            let mut rel = new_noad(REL_NOAD, tag);
            rel.nucleus = mlist_field(vec![noad_item(op)]);
            return vec![noad_item(rel)];
        }
        if cmd == "\\substack" {
            if let Some(arr) = self.find_atom(self.body(a), &|x| self.is(x, AtomType::Array)) {
                return vec![noad_item(self.subarray(arr, ctx, 'c'))];
            }
        }
        // bbm.sty's \mathbbm (its expansion is \mathbb{#1}): letters and digits in the outline alphabet
        if cmd == "\\mathbbm" && self.eng.fams.contains_key(&tables::fam::BBM) {
            return self.list(self.body(a), Ctx { bbm: true, ..ctx });
        }
        // a package command read with its arguments (physics' \cos[2](x), ...) is its expansion
        let read_with_args =
            matches!(self.kind(a), AtomKind::Macro(m) if m.argument_template.is_some());
        if !read_with_args {
            if let Some(tpl) = self.template(cmd, tag) {
                return tpl;
            }
        }
        self.list(self.body(a), ctx)
    }

    fn macro_arg(&self, a: AtomId) -> Option<AtomId> {
        self.body(a)
            .unwrap_or(&[])
            .iter()
            .copied()
            .find(|&x| self.is(x, AtomType::MacroArgument))
    }

    fn mod_letters(&self, ctx: Ctx, tag: Tag) -> Vec<MItem> {
        let rm = Ctx {
            fam: self.eng.role.rm,
            ..ctx
        };
        "mod"
            .chars()
            .map(|ch| {
                let code = self
                    .eng
                    .data
                    .meanings
                    .mathcode
                    .get(&ch.to_string())
                    .copied()
                    .unwrap_or(0);
                self.math_char(code, rm, tag)
            })
            .collect()
    }

    /// amsmath \pmod / \pod: \allowbreak\mkern18mu or 8mu ( [mod\mkern6mu] #1 )
    pub fn pmod(&self, a: AtomId, ctx: Ctx, with_mod: bool) -> Vec<MItem> {
        let tag = tg(a);
        let arg = self.macro_arg(a);
        let mut out = vec![MItem::Node(Node::Penalty { penalty: 0, tag })];
        out.push(self.mu_kern(if ctx.display { 18 } else { 8 } * PT, tag));
        out.push(self.math_char(self.math_code_of("(", ctx).unwrap_or(0), ctx, tag));
        if with_mod {
            // \operator@font mod: a group with the letters in the operator font
            let letters = self.mod_letters(ctx, tag);
            out.push(noad_item(self.group_noad(letters, tag)));
            out.push(self.mu_kern(6 * PT, tag));
        }
        out.extend(self.list(arg.and_then(|x| self.body(x)), ctx));
        out.push(self.math_char(self.math_code_of(")", ctx).unwrap_or(0), ctx, tag));
        out
    }

    /// amsmath \sideset#1#2#3: box0 = #3 measured in display style; box2 an empty \vbox of box0's height and
    /// depth; box4 = {\copy2 #1}, box6 = {#3\nolimits#2}; then \hbox to\dimen@{}\mathop{\kern-\dimen@\box4\box6}.
    pub fn sideset(&self, a: AtomId, ctx: Ctx) -> Option<Vec<MItem>> {
        let tag = tg(a);
        let mut args: Vec<(f64, AtomId)> = Vec::new();
        for &x in self.body(a).unwrap_or(&[]) {
            if let AtomKind::MacroArgument { argument_index } = self.kind(x) {
                if !args.iter().any(|(i, _)| i == argument_index) {
                    args.push((*argument_index, x));
                }
            }
        }
        let arg = |i: f64| args.iter().find(|(k, _)| *k == i).map(|(_, x)| *x);
        let (a1, a2, a3) = (arg(1.0)?, arg(2.0)?, arg(3.0)?);
        let display = |items: Vec<MItem>| {
            self.math_box(
                vec![
                    style_item(DISPLAY_STYLE, tag),
                    noad_item(self.group_noad(items, tag)),
                ],
                TEXT_STYLE,
                tag,
            )
        };
        let operator = || self.list(self.body(a3), ctx);
        let with_scripts = |mut base: Vec<MItem>, scripts: AtomId| {
            for x in self.visible(self.body(scripts)) {
                self.atom(x, ctx, &mut base);
            }
            base
        };
        let box0 = display(operator());
        let mut box2 = new_null_box(tag);
        box2.vertical = true;
        box2.height = box0.height;
        box2.depth = box0.depth;
        let box4 = display(with_scripts(vec![noad_item(self.box_noad(box2, tag))], a1));
        let mut op = operator();
        if let Some(MItem::Noad(last)) = op.last_mut() {
            if last.kind == OP_NOAD {
                last.subtype = NO_LIMITS; // \nolimits
            }
        }
        let box6 = display(with_scripts(op, a2));
        let dimen = box4.width + box0.width - box6.width;
        let mut spacer = new_null_box(tag);
        spacer.width = dimen;
        let mut result = new_noad(OP_NOAD, tag);
        result.nucleus = mlist_field(vec![
            MItem::Node(Node::Kern(KernNode {
                width: -dimen,
                subtype: EXPLICIT,
                tag,
                italic: false,
            })),
            noad_item(self.box_noad(box4, tag)),
            noad_item(self.box_noad(box6, tag)),
        ]);
        Some(vec![
            noad_item(self.box_noad(spacer, tag)),
            noad_item(result),
        ])
    }

    /// amsmath \mod: \allowbreak\mkern18mu or 12mu {\operator@font mod}\,\,#1
    pub fn mod_(&self, a: AtomId, ctx: Ctx) -> Vec<MItem> {
        let tag = tg(a);
        let arg = self.macro_arg(a);
        let mut out = vec![MItem::Node(Node::Penalty { penalty: 0, tag })];
        out.push(self.mu_kern(if ctx.display { 18 } else { 12 } * PT, tag));
        let letters = self.mod_letters(ctx, tag);
        out.push(noad_item(self.group_noad(letters, tag)));
        for _ in 0..2 {
            out.extend(self.template("\\,", tag).unwrap_or_default());
        }
        out.extend(self.list(arg.and_then(|x| self.body(x)), ctx));
        out
    }
}
