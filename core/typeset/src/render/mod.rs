//! The picture path: LaTeX -> the SVG the app puts into documents (exported, copied and Office images), laid out
//! exactly as the editor lays it out. Ported from ui/kernel/src/render (svg.ts, layout-runtime.ts, fonts.ts,
//! spacing.ts, ntx-profile.ts) and the renderSvg path of ui/kernel/src/layout/index.ts.
//!
//! LaTeX -> compatibility macros (expand::for_layout) -> atoms (parse::parse_for_layout) -> noads (layout::Adapter)
//! -> boxes (TeX's math typesetter) -> placed glyphs (shipout) -> SVG (svg::formula_svg_body).

pub mod data;
pub mod fonts;

pub use crate::svg::SvgFormula;
pub use fonts::{ChineseFont, LetterFont};

use crate::layout::{Adapter, Engine, EngineOptions};
use crate::nodes::{Node, Tag};
use crate::pack::hpack_natural;
use crate::parse::atoms::array::array_data;
use crate::parse::{
    parse_for_layout_with_errors, AtomId, AtomType, BranchName, DefaultMode, ParseOptions, Tree,
};
use crate::shipout::{ship_out, PlacedGlyph, PlacedRule};
use crate::spacing::Spacing;
use crate::svg::{formula_svg_body, Oval, SvgOptions};
use crate::tfm::{NativeMeasure, NativeMetrics};
use crate::Typesetter;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// How a picture is drawn (EngineSvgOptions).
#[derive(Clone, Debug)]
pub struct EngineSvgOptions {
    pub display_mode: bool,
    /// size of the formula's text (LaTeX's 10pt is scaled to it)
    pub font_size_px: f64,
    pub color: String,
    /// prefix of the glyph definitions' ids (unique when several pictures share a page); None: "vtx-"
    pub id_prefix: Option<String>,
    pub letter: LetterFont,
    pub chinese: ChineseFont,
    /// the user's spacing adjustments (percentages by key); None: LaTeX's
    pub spacing: Option<Spacing>,
}

impl Default for EngineSvgOptions {
    fn default() -> Self {
        EngineSvgOptions {
            display_mode: true,
            font_size_px: 16.0,
            color: "#000000".into(),
            id_prefix: None,
            letter: LetterFont::Katex,
            chinese: ChineseFont::System,
            spacing: None,
        }
    }
}

/// Measures characters of system fonts (Chinese in \text): family list, text, style words. The app sets it once;
/// without it every such character is missing from the fonts, as in the TypeScript tests (no canvas in Node).
pub type MeasureHook = Rc<dyn Fn(&str, &str, &str) -> Option<NativeMetrics>>;

/// Rewrites the formula before it is read (the app's custom symbols); none by default.
pub type ExpandHook = Rc<dyn Fn(&str) -> String>;

thread_local! {
    static MEASURE: RefCell<Option<MeasureHook>> = const { RefCell::new(None) };
    static EXPAND: RefCell<Option<ExpandHook>> = const { RefCell::new(None) };
    static ENGINES: RefCell<HashMap<LetterFont, Rc<RefCell<Engine>>>> = RefCell::new(HashMap::new());
    static MACOS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Set (or clear) how system fonts are measured on this thread. The engines are made again, so no character
/// keeps a measurement of the former hook.
pub fn set_native_measure(hook: Option<MeasureHook>) {
    MEASURE.with(|m| *m.borrow_mut() = hook);
    ENGINES.with(|e| e.borrow_mut().clear());
}

/// Set (or clear) the custom-symbol expansion on this thread.
pub fn set_custom_symbols(hook: Option<ExpandHook>) {
    EXPAND.with(|e| *e.borrow_mut() = hook);
}

/// Name the fonts as a Mac does (true) or as Windows does (false, the default; also the tests').
pub fn set_macos_font_names(macos: bool) {
    MACOS.with(|m| m.set(macos));
}

fn engine(letter: LetterFont) -> Result<Rc<RefCell<Engine>>, String> {
    if let Some(e) = ENGINES.with(|e| e.borrow().get(&letter).cloned()) {
        return Ok(e);
    }
    let layout_data = match letter {
        LetterFont::Katex => data::cm(),
        LetterFont::Times => data::ntx(),
    };
    // the measurement asks the thread's hook
    let measure: NativeMeasure = Rc::new(|family: &str, text: &str, style: &str| {
        MEASURE.with(|m| m.borrow().as_ref().and_then(|f| f(family, text, style)))
    });
    let e = Engine::new(
        layout_data,
        EngineOptions {
            measure,
            rare_integrals: Some(data::rare_integrals()),
            double_struck: Some(data::double_struck()),
            exam_zh: Some(data::exam_zh_source()),
        },
    )?;
    let e = Rc::new(RefCell::new(e));
    ENGINES.with(|m| m.borrow_mut().insert(letter, e.clone()));
    Ok(e)
}

/// The message the original's mhchem error gives the caller (the thrown pair, as a string).
fn mhchem_message(code: &str) -> String {
    let text = match code {
        "ExtraCloseMissingOpen" => "Extra close brace or missing open brace",
        "MhchemBugT" => "mhchem bug T. Please report.",
        "MhchemBugP" => "mhchem bug P. Please report.",
        "MhchemBugA" => "mhchem bug A. Please report.",
        "MhchemBugU" => "mhchem bug U. Please report.",
        "MhchemErrorBond" => "mhchem Error. Unknown bond type",
        other => other,
    };
    format!("{code},{text}")
}

/// Every atom of the formula, parents before their children.
fn each_atom(tree: &Tree, roots: &[AtomId], visit: &mut dyn FnMut(AtomId)) {
    for &a in roots {
        visit(a);
        for name in BranchName::ALL {
            if let Some(b) = tree.branch(a, name) {
                each_atom(tree, b, visit);
            }
        }
        if let Some(d) = array_data(tree, a) {
            for row in &d.rows {
                for cell in row.iter().flatten() {
                    each_atom(tree, cell, visit);
                }
            }
        }
    }
}

/// What the layout gives the drawing: the formula's atoms, the adapter that laid them out, the packed box and
/// its shipped glyphs and rules.
struct Laid<'a> {
    tree: &'a Tree,
    adapter: &'a Adapter<'a>,
    b: &'a crate::nodes::BoxNode,
    ship: &'a crate::shipout::ShipResult<'a>,
}

/// The formula's box and its glyphs and rules placed as TeX ships them out (sp), for comparison with LaTeX.
#[derive(Clone, Debug)]
pub struct Shipped {
    pub height: i64,
    pub depth: i64,
    pub width: i64,
    pub glyphs: Vec<PlacedGlyph>,
    pub rules: Vec<PlacedRule>,
}

/// Lay out `latex` as `render_engine_svg` does and return what TeX ships out, without drawing it. The same
/// errors, except those of the drawing (missing outlines).
pub fn layout_formula(latex: &str, opts: &EngineSvgOptions) -> Result<Shipped, String> {
    with_layout(latex, opts, |l| {
        Ok(Shipped {
            height: l.b.height,
            depth: l.b.depth,
            width: l.b.width,
            glyphs: l.ship.glyphs.clone(),
            rules: l.ship.rules.clone(),
        })
    })
}

/// Lay out `latex` (one formula, or rows already joined into one environment) and draw it. Errors as the
/// original's: "Unsupported LaTeX: ..." for commands the engine cannot typeset, missing outlines, mhchem errors.
pub fn render_engine_svg(latex: &str, opts: &EngineSvgOptions) -> Result<SvgFormula, String> {
    with_layout(latex, opts, |l| draw(l, opts))
}

/// Lay out `latex` and hand the result to `then`; the layout's errors come first.
fn with_layout<R>(
    latex: &str,
    opts: &EngineSvgOptions,
    then: impl FnOnce(&Laid) -> Result<R, String>,
) -> Result<R, String> {
    let expanded = crate::expand::for_layout(latex);
    let expanded = match EXPAND.with(|e| e.borrow().clone()) {
        Some(f) => f(&expanded),
        None => expanded,
    };
    let parse_options = ParseOptions {
        default_mode: if opts.display_mode {
            DefaultMode::Math
        } else {
            DefaultMode::InlineMath
        },
        ..ParseOptions::default()
    };
    let (tree, errors) = parse_for_layout_with_errors(&expanded, &parse_options);
    if let Some(e) = errors.iter().find(|e| e.code == "mhchem") {
        return Err(mhchem_message(e.arg.as_deref().unwrap_or("")));
    }
    // the root's body, its `first` atom included (as the original's root.body)
    let atoms: Vec<AtomId> = tree
        .branch(tree.root, BranchName::Body)
        .cloned()
        .unwrap_or_default();
    let eng_cell = engine(opts.letter)?;
    let mut eng = eng_cell.borrow_mut();
    eng.set_spacing(opts.spacing.as_ref());
    *eng.fallback_family.borrow_mut() = opts.chinese.family(MACOS.with(|m| m.get())).to_string();
    let eng = &*eng;
    let adapter = Adapter::new(eng, &tree);
    let mut mlist = adapter.formula(&atoms, opts.display_mode);
    let hl =
        Typesetter::new(&eng.env).mlist_to_hlist(&mut mlist, crate::noads::TEXT_STYLE, false)?;
    if let Some(e) = adapter.take_error() {
        return Err(e);
    }
    let on = || Node::Math {
        width: 0,
        subtype: 0,
        tag: None,
    };
    let mut list = vec![on()];
    list.extend(hl);
    list.push(on());
    let b = hpack_natural(list, None);
    let ship = ship_out(&b);
    // what the engine could not typeset: unknown commands, raw LaTeX
    let mut unknown: Vec<String> = Vec::new();
    each_atom(&tree, &atoms, &mut |a| {
        let at = tree.atom(a);
        let name = match at.type_ {
            Some(AtomType::Latex) => at.value.clone().unwrap_or_default(),
            Some(AtomType::Error)
                if at.command.is_empty() || !adapter.knows_command(&at.command) =>
            {
                if at.command.is_empty() {
                    at.value.clone().unwrap_or_default()
                } else {
                    at.command.clone()
                }
            }
            _ => return,
        };
        if !name.is_empty() && !unknown.contains(&name) {
            unknown.push(name);
        }
    });
    if !unknown.is_empty() {
        let first: Vec<&str> = unknown.iter().take(5).map(String::as_str).collect();
        return Err(format!("Unsupported LaTeX: {}", first.join(", ")));
    }
    then(&Laid {
        tree: &tree,
        adapter: &adapter,
        b: &b,
        ship: &ship,
    })
}

/// Draw a laid-out formula as SVG.
fn draw(l: &Laid, opts: &EngineSvgOptions) -> Result<SvgFormula, String> {
    let (tree, adapter, b, ship) = (l.tree, l.adapter, l.b, l.ship);
    let ntx = opts.letter == LetterFont::Times;
    let atom_of = |tag: Tag| Adapter::tag_atom(tag).filter(|a| (a.0 as usize) < tree.atoms.len());
    let atom_color =
        |tag: Tag| atom_of(tag).and_then(|a| tree.atom(a).style.str("color").map(str::to_string));
    let hide = |tag: Tag| atom_of(tag).is_some_and(|a| tree.is(a, AtomType::Placeholder));
    // contour ovals over the integral signs of \oiiint atoms (their own glyphs)
    let mut ovals = Vec::new();
    for &t in adapter.ovals.borrow().iter() {
        let signs: Vec<_> = ship.glyphs.iter().filter(|g| g.tag == Some(t)).collect();
        if signs.is_empty() {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        for g in &signs {
            let i = g.font.char_info(g.ch);
            x0 = x0.min(g.x);
            y0 = y0.min(g.y - g.font.char_height(&i));
            x1 = x1.max(g.x + g.font.char_width(&i));
            y1 = y1.max(g.y + g.font.char_depth(&i));
        }
        let (cx, cy) = ((x0 + x1) as f64 / 2.0, (y0 + y1) as f64 / 2.0);
        let (rx, ry) = ((x1 - x0) as f64 * 0.36, (y1 - y0) as f64 * 0.16);
        ovals.push(Oval {
            x0: cx - rx,
            x1: cx + rx,
            y0: cy - ry,
            y1: cy + ry,
            thickness: crate::arith::js_round(signs[0].font.size as f64 * 0.04),
            tag: Some(t),
        });
    }
    let glyphs = |tfm: &str| data::glyph_table(ntx, tfm);
    let svg = formula_svg_body(
        b,
        ship,
        &SvgOptions {
            px_per_em: opts.font_size_px,
            glyphs: &glyphs,
            color: Some(opts.color.clone()),
            atom_color: Some(&atom_color),
            hide_glyph: Some(&hide),
            ovals,
            overlays: Vec::new(),
            id_prefix: opts.id_prefix.clone(),
        },
    );
    if !svg.missing.is_empty() {
        return Err(format!(
            "TexType has no outlines for the fonts {}.",
            svg.missing.join(", ")
        ));
    }
    Ok(svg)
}
