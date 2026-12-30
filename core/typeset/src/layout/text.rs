//! Text in restricted horizontal mode: TeX's main loop for characters (tex.web 1034-1044) with ligatures, kerns,
//! boundary characters, inter-word glue and space factors. No discretionaries (restricted horizontal mode).
//! Ported from ui/kernel/src/layout/text.ts.

use crate::arith::{div, js_round, xn_over_d};
use crate::nodes::{
    new_character, new_glue, new_kern, GlueSpec, KernNode, Node, Tag, ACC_KERN, NORMAL,
};
use crate::pack::hpack_natural;
use crate::tfm::{Font, LigKern, KERN_FLAG, LIG_TAG, STOP_FLAG};

const NON_CHAR: i64 = 256;

/// \sfcode values under LaTeX's \nonfrenchspacing.
pub fn latex_sf_code(c: i64) -> i64 {
    if (65..=90).contains(&c) {
        return 999;
    }
    match u8::try_from(c).map(char::from) {
        Ok('.' | '?' | '!') => 3000,
        Ok(':') => 2000,
        Ok(';') => 1500,
        Ok(',') => 1250,
        Ok(')' | '\'' | ']') => 0,
        _ => 1000,
    }
}

/// A character of input text, or a space; or an accented letter the font has no character for, set with TeX's
/// \accent (`code` the letter, `accent` the accent character, `composed` the Unicode letter for a font that has it).
#[derive(Clone, Debug)]
pub enum TextToken {
    Char {
        code: i64,
        tag: Tag,
    },
    Space {
        tag: Tag,
    },
    /// TeX's control space (`\ `, `~`, a typed no-break space): the font's space, never folded, without the space
    /// factor
    FixedSpace {
        tag: Tag,
    },
    Accent {
        accent: i64,
        code: i64,
        composed: i64,
        below: bool,
        tag: Tag,
    },
}

/// font_bchar, font_false_bchar, bchar_label (tex.web 573, 576).
fn boundary(f: &Font) -> (i64, i64, i64) {
    let mut bchar = 256;
    let mut bch_label = 0o77777;
    let lk = &f.lig_kern;
    if let (Some(first), Some(last)) = (lk.first(), lk.last()) {
        if first.skip == 255 {
            bchar = first.next;
        }
        if last.skip == 255 {
            bch_label = 256 * last.op + last.rem;
        }
    }
    let mut false_bchar = bchar;
    if bchar <= f.ec && bchar >= f.bc && f.char_info(bchar).exists {
        false_bchar = NON_CHAR;
    }
    let label = if (bch_label as usize) < lk.len() {
        bch_label
    } else {
        -1
    };
    (bchar, false_bchar, label)
}

fn acc_kern(width: i64, tag: Tag) -> Node {
    Node::Kern(KernNode {
        width,
        subtype: ACC_KERN,
        tag,
        italic: false,
    })
}

/// TeX's \accent (tex.web 1123-1125): the accent character over the letter, kerned to its centre and the font's
/// slant, shifted by the difference of the letter's height and the x-height. A cedilla on a letter taller than 1ex
/// is centred under it instead (ot1enc.def \c).
fn make_accent(f: &Font, accent: i64, code: i64, below: bool, tag: Tag) -> Vec<Node> {
    let ai = f.char_info(accent);
    let x = f.param(5);
    let s = f.param(1) as f64 / 65536.0;
    let a = f.char_width(&ai);
    let i = f.char_info(code);
    let t = f.param(1) as f64 / 65536.0;
    let w = f.char_width(&i);
    let h = f.char_height(&i);
    let mut p = new_character(f.clone(), accent, tag);
    if below && h != x {
        let k = div(w - a, 2);
        return vec![
            new_character(f.clone(), code, tag),
            new_kern(k - w, tag),
            p,
            new_kern(w - k - a, tag),
        ];
    }
    if h != x {
        let mut b = hpack_natural(vec![p], tag);
        b.shift = x - h;
        p = Node::Box(b);
    }
    let delta = js_round((w - a) as f64 / 2.0 + h as f64 * t - x as f64 * s);
    vec![
        acc_kern(delta, tag),
        p,
        acc_kern(-a - delta, tag),
        new_character(f.clone(), code, tag),
    ]
}

impl super::Adapter<'_> {
    // TeX sees a shaped run as a single character so its advance participates in packing.
    // The editor needs individual character tags for caret stops.
    fn native_nodes(&self, run: &[(i64, Tag)], f: &Font, out: &mut Vec<Node>) {
        if let Some(fonts) = self.fonts {
            let family = self.eng.fallback_family.borrow();
            // A shaped run becomes one tagged TeX character, with a single ink and weight.
            let attributes = |tag| {
                let atom = Self::tag_atom(tag);
                let color = atom.and_then(|a| self.color(a));
                let series = atom.and_then(|a| self.style_str(a, "fontSeries"));
                (color, matches!(series, Some("b" | "bx")))
            };
            for run in run.chunk_by(|a, b| attributes(a.1) == attributes(b.1)) {
                let text = run
                    .iter()
                    .map(|&(c, _)| char::from_u32(c as u32))
                    .collect::<Option<String>>();
                let Some(text) = text else {
                    self.fail("Invalid native text character".into());
                    return;
                };
                let (code, tag) = run[0];
                let style = if attributes(tag).1 { "bold" } else { "" };
                match fonts.shape(&family, &text, style) {
                    Ok(shaped) => {
                        let face =
                            crate::tfm::TexFont::shaped(&family, f.size, text, shaped, style);
                        out.push(new_character(face, code, tag));
                    }
                    Err(error) => self.fail(error),
                }
            }
        } else {
            let fb = self.eng.fallback(f.size);
            for &(code, tag) in run {
                if fb.char_info(code).exists {
                    out.push(new_character(fb.clone(), code, tag));
                }
            }
        }
    }

    /// TeX's main loop for characters, ligatures, kerns and glue in one text font.
    pub(super) fn typeset_text(&self, tokens: &[TextToken], f: &Font) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        let mut space_factor = 1000;
        let mut i = 0;
        let in_font = |c: i64| c >= f.bc && c <= f.ec && f.char_info(c).exists;
        while i < tokens.len() {
            match &tokens[i] {
                TextToken::Space { tag } => {
                    out.push(Node::Glue(new_glue(space_glue(f, space_factor), *tag)));
                    i += 1;
                }
                TextToken::FixedSpace { tag } => {
                    out.push(Node::Glue(new_glue(space_glue(f, 1000), *tag)));
                    i += 1;
                }
                TextToken::Accent {
                    accent,
                    code,
                    composed,
                    below,
                    tag,
                } => {
                    i += 1;
                    if in_font(*accent) && in_font(*code) {
                        out.extend(make_accent(f, *accent, *code, *below, *tag));
                    } else {
                        self.native_nodes(&[(*composed, *tag)], f, &mut out);
                    }
                    space_factor = 1000;
                }
                TextToken::Char { code, .. } => {
                    let native = !in_font(*code);
                    let mut run: Vec<(i64, Tag)> = Vec::new();
                    while let Some(TextToken::Char { code, tag }) = tokens.get(i) {
                        if in_font(*code) == native {
                            break;
                        }
                        run.push((*code, *tag));
                        i += 1;
                    }
                    if native {
                        for &(code, _) in &run {
                            space_factor = adjust_space_factor(space_factor, code);
                        }
                        self.native_nodes(&run, f, &mut out);
                        continue;
                    }
                    space_factor = lig_kern_run(&run, f, &mut out, space_factor);
                }
            }
        }
        out
    }
}

fn adjust_space_factor(space_factor: i64, c: i64) -> i64 {
    let s = latex_sf_code(c);
    if s == 1000 {
        1000
    } else if s < 1000 {
        if s > 0 {
            s
        } else {
            space_factor
        }
    } else if space_factor < 1000 {
        1000
    } else {
        s
    }
}

/// tex.web 1042-1044: inter-word glue for the current space factor.
fn space_glue(f: &Font, space_factor: i64) -> GlueSpec {
    let mut g = GlueSpec {
        width: f.param(2),
        stretch: f.param(3),
        stretch_order: NORMAL as usize,
        shrink: f.param(4),
        shrink_order: NORMAL as usize,
    };
    if space_factor == 1000 {
        return g;
    }
    if space_factor >= 2000 {
        g.width += f.param(7);
    }
    g.stretch = xn_over_d(g.stretch, space_factor, 1000);
    g.shrink = xn_over_d(g.shrink, 1000, space_factor);
    g
}

/// An entry of TeX's lig_stack: a character node or a lig item (pseudo-ligature).
#[derive(Clone)]
struct LigItem {
    is_char: bool,
    ch: i64,
    /// lig_ptr of a lig item: the original character it stands for
    lig_ptr: Option<(i64, Tag)>,
    tag: Tag,
}

#[derive(Clone, Copy)]
enum Label {
    Wrapup,
    Move,
    Move1,
    Move2,
    Lookahead,
    Lig,
    Lig1,
    Lig2,
    MoveLig,
}

/// The inner ligature/kern loop for one run of characters (tex.web 1034-1040), as a literal state machine over
/// TeX's labels. A ligature replaces the characters after `cur_q` by one char node.
#[allow(unused_assignments)]
fn lig_kern_run(run: &[(i64, Tag)], f: &Font, out: &mut Vec<Node>, sf: i64) -> i64 {
    let (font_bchar, false_bchar, bchar_label) = boundary(f);
    let mut space_factor = sf;
    let mut bchar = font_bchar;
    let mut pos = 0;
    let mut cur_r: i64 = 0;
    let mut lig_stack: Vec<LigItem>;
    let mut ligature_present = false;
    let mut lft_hit = false;
    let mut rt_hit = false;
    let mut main_i = f.char_info(0);
    let mut main_j = f.lig_kern.first().copied().unwrap_or(LigKern {
        skip: 0,
        next: 0,
        op: 0,
        rem: 0,
    });

    let (first_code, first_tag) = run[pos];
    pos += 1;
    space_factor = adjust_space_factor(space_factor, first_code);
    lig_stack = vec![LigItem {
        is_char: true,
        ch: first_code,
        lig_ptr: None,
        tag: first_tag,
    }];
    let mut cur_l = first_code;
    let mut lig_tag = first_tag;
    let mut cur_q = out.len();
    let mut main_k = bchar_label;
    let mut label = if main_k < 0 {
        Label::Move2
    } else {
        cur_r = cur_l;
        cur_l = NON_CHAR;
        Label::Lig1
    };

    // new_ligature(main_f, cur_l, link(cur_q)): replaces the chars after cur_q
    macro_rules! pack_lig {
        ($z:expr) => {{
            let tag = out.get(cur_q).and_then(|n| n.tag()).or(lig_tag);
            out.truncate(cur_q);
            out.push(new_character(f.clone(), cur_l, tag));
            if lft_hit {
                lft_hit = false;
            }
            if $z && lig_stack.is_empty() {
                rt_hit = false;
            }
            ligature_present = false;
        }};
    }
    macro_rules! wrapup {
        ($z:expr) => {{
            if cur_l < NON_CHAR && ligature_present {
                pack_lig!($z);
            }
        }};
    }

    loop {
        match label {
            Label::Wrapup => {
                wrapup!(rt_hit);
                label = Label::Move;
            }
            Label::Move => {
                if lig_stack.is_empty() {
                    return space_factor;
                }
                cur_q = out.len();
                cur_l = lig_stack[0].ch;
                label = Label::Move1;
            }
            Label::Move1 => {
                label = if lig_stack[0].is_char {
                    Label::Move2
                } else {
                    Label::MoveLig
                };
            }
            Label::Move2 => {
                if cur_l < f.bc || cur_l > f.ec || !f.char_info(cur_l).exists {
                    return space_factor;
                }
                main_i = f.char_info(cur_l);
                let top = lig_stack.remove(0);
                out.push(new_character(f.clone(), cur_l, top.tag));
                lig_tag = top.tag;
                label = Label::Lookahead;
            }
            Label::Lookahead => {
                if pos < run.len() {
                    let (code, tag) = run[pos];
                    pos += 1;
                    space_factor = adjust_space_factor(space_factor, code);
                    lig_stack = vec![LigItem {
                        is_char: true,
                        ch: code,
                        lig_ptr: None,
                        tag,
                    }];
                    cur_r = code;
                    if cur_r == false_bchar {
                        cur_r = NON_CHAR;
                    }
                } else {
                    cur_r = bchar;
                    lig_stack = Vec::new();
                }
                label = Label::Lig;
            }
            Label::Lig => {
                if main_i.tag != LIG_TAG || cur_r == NON_CHAR {
                    label = Label::Wrapup;
                    continue;
                }
                main_k = f.lig_kern_start(&main_i) as i64;
                main_j = f.lig_kern[main_k as usize];
                if main_j.skip <= STOP_FLAG {
                    label = Label::Lig2;
                    continue;
                }
                main_k = f.lig_kern_restart(&main_j) as i64;
                label = Label::Lig1;
            }
            Label::Lig1 => {
                main_j = f.lig_kern[main_k as usize];
                label = Label::Lig2;
            }
            Label::Lig2 => {
                let j = main_j;
                if j.next == cur_r && j.skip <= STOP_FLAG {
                    if j.op >= KERN_FLAG {
                        wrapup!(rt_hit);
                        out.push(new_kern(f.char_kern(&j), lig_tag));
                        label = Label::Move;
                        continue;
                    }
                    if cur_l == NON_CHAR {
                        lft_hit = true;
                    } else if lig_stack.is_empty() {
                        rt_hit = true;
                    }
                    let mut next: Option<Label> = None;
                    match j.op {
                        1 | 5 => {
                            cur_l = j.rem;
                            main_i = f.char_info(cur_l);
                            ligature_present = true;
                        }
                        2 | 6 => {
                            cur_r = j.rem;
                            if lig_stack.is_empty() {
                                lig_stack = vec![LigItem {
                                    is_char: false,
                                    ch: cur_r,
                                    lig_ptr: None,
                                    tag: None,
                                }];
                                bchar = NON_CHAR;
                            } else if lig_stack[0].is_char {
                                let p = lig_stack[0].clone();
                                lig_stack = vec![LigItem {
                                    is_char: false,
                                    ch: cur_r,
                                    lig_ptr: Some((p.ch, p.tag)),
                                    tag: None,
                                }];
                            } else {
                                lig_stack[0].ch = cur_r;
                            }
                        }
                        3 => {
                            cur_r = j.rem;
                            lig_stack.insert(
                                0,
                                LigItem {
                                    is_char: false,
                                    ch: cur_r,
                                    lig_ptr: None,
                                    tag: None,
                                },
                            );
                        }
                        7 | 11 => {
                            wrapup!(false);
                            cur_q = out.len();
                            cur_l = j.rem;
                            main_i = f.char_info(cur_l);
                            ligature_present = true;
                        }
                        _ => {
                            cur_l = j.rem;
                            ligature_present = true;
                            next = Some(if lig_stack.is_empty() {
                                Label::Wrapup
                            } else {
                                Label::Move1
                            });
                        }
                    }
                    if let Some(n) = next {
                        label = n;
                        continue;
                    }
                    if j.op > 4 && j.op != 7 {
                        label = Label::Wrapup;
                        continue;
                    }
                    if cur_l < NON_CHAR {
                        label = Label::Lig;
                        continue;
                    }
                    main_k = bchar_label;
                    label = Label::Lig1;
                    continue;
                }
                if j.skip == 0 {
                    main_k += 1;
                } else {
                    if j.skip >= STOP_FLAG {
                        label = Label::Wrapup;
                        continue;
                    }
                    main_k += j.skip + 1;
                }
                label = Label::Lig1;
            }
            Label::MoveLig => {
                let top = lig_stack.remove(0);
                if let Some((ch, tag)) = top.lig_ptr {
                    out.push(new_character(f.clone(), ch, tag));
                }
                main_i = f.char_info(cur_l);
                ligature_present = true;
                if lig_stack.is_empty() {
                    if top.lig_ptr.is_some() {
                        label = Label::Lookahead;
                        continue;
                    }
                    cur_r = bchar;
                } else {
                    cur_r = lig_stack[0].ch;
                }
                label = Label::Lig;
            }
        }
    }
}
