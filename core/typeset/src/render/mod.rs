//! The picture path: LaTeX -> the SVG the app puts into documents (exported, copied and Office images), laid out
//! exactly as the editor lays it out. Ported from ui/kernel/src/render (svg.ts, layout-runtime.ts, fonts.ts,
//! spacing.ts, ntx-profile.ts) and the renderSvg path of ui/kernel/src/layout/index.ts.
//!
//! LaTeX -> atoms (parse::parse_for_layout, which reads the command table) -> noads (layout::Adapter)
//! -> boxes (TeX's math typesetter) -> placed glyphs (shipout) -> SVG (svg::formula_svg_body).

pub mod data;
pub mod fonts;

pub use crate::svg::SvgFormula;
pub use fonts::{ChineseFont, LetterFont};

use crate::geometry::{
    caret_metrics, compute_regions, propagate_regions, CaretMetrics, Laid as GeometryLaid, Region,
};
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
use crate::view::{view_of, View, ViewOptions};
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
pub(crate) struct Laid<'a> {
    pub tree: &'a Tree,
    pub adapter: &'a Adapter<'a>,
    b: &'a crate::nodes::BoxNode,
    ship: &'a crate::shipout::ShipResult<'a>,
    /// the font scale every atom was set at (editor layouts)
    scales: Option<HashMap<u32, f64>>,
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
pub(crate) fn with_layout<R>(
    latex: &str,
    opts: &EngineSvgOptions,
    then: impl FnOnce(&Laid) -> Result<R, String>,
) -> Result<R, String> {
    lay_out(latex, opts, false, then)
}

/// A formula laid out as the editor lays it out, for its geometry (geometry::build_editor_geometry): an operator
/// just typed keeps its place, the scale every atom is set at is recorded for the caret, and empty slots and rows get
/// a place for their caret. Commands the engine cannot typeset stay in the formula (the editor shows their LaTeX).
pub fn editor_layout<R>(
    latex: &str,
    opts: &EngineSvgOptions,
    then: impl FnOnce(&EditorLaid) -> R,
) -> Result<R, String> {
    let tree = parse_for_editor(latex)?;
    editor_layout_tree(&tree, opts, then)
}

/// editor_layout of a formula already read (the editing model's).
pub fn editor_layout_tree<R>(
    tree: &Tree,
    opts: &EngineSvgOptions,
    then: impl FnOnce(&EditorLaid) -> R,
) -> Result<R, String> {
    lay_out_tree(tree, opts, true, None, |l| {
        let caret = caret_metrics(l.adapter.caret_fonts());
        let mut regions = compute_regions(l.ship, caret.strut_height, caret.strut_depth);
        let root = l.tree.root;
        propagate_regions(l.tree, &mut regions, Some(root));
        // the root spans the whole formula (hit-testing starts there)
        let empty = l.b.width == 0 && l.b.height == 0 && l.b.depth == 0;
        regions.set(
            root.0,
            Region {
                x0: 0.0,
                x1: l.b.width as f64,
                y0: if empty {
                    -7.5 * 65536.0
                } else {
                    -l.b.height as f64
                },
                y1: if empty {
                    2.5 * 65536.0
                } else {
                    l.b.depth as f64
                },
                baseline: 0.0,
                scale: 1.0,
                has_glyph: false,
            },
        );
        // explicit alignment markers on the main row (the editor aligns rows on them)
        let align_markers: Vec<f64> = l
            .tree
            .branch(root, BranchName::Body)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter(|&&a| l.adapter.class_of(a) == Some("kernel-align-marker"))
            .map(|&a| regions.get(a.0).map_or(0.0, |r| r.x0))
            .collect();
        let scales = l.scales.clone().unwrap_or_default();
        // what the editor draws: placeholders hidden (the window draws their markers)
        let parts = Parts::of(l, opts);
        let glyphs = |tfm: &str| data::glyph_table(parts.ntx, tfm);
        let view = view_of(
            l.b,
            l.ship,
            &ViewOptions {
                px_per_em: opts.font_size_px,
                glyphs: &glyphs,
                atom_color: Some(&parts.atom_color),
                hide_glyph: Some(&parts.hide),
                ovals: &parts.ovals,
                color: Some(&opts.color),
            },
        );
        Ok(then(&EditorLaid {
            view,
            tree: l.tree,
            geometry: GeometryLaid {
                tree: l.tree,
                ship: l.ship,
                regions: &regions,
                width: l.b.width as f64,
                height: l.b.height as f64,
                depth: l.b.depth as f64,
                scales: &scales,
            },
            caret,
            align_markers,
        }))
    })
}

/// What an editor layout gives: the atoms, what the geometry reads, the caret's metrics and the x of the explicit
/// alignment markers of the main row.
pub struct EditorLaid<'l> {
    /// what to draw (px around the reference point)
    pub view: View,
    pub tree: &'l Tree,
    pub geometry: GeometryLaid<'l>,
    pub caret: CaretMetrics,
    pub align_markers: Vec<f64>,
}

fn lay_out<R>(
    latex: &str,
    opts: &EngineSvgOptions,
    editor: bool,
    then: impl FnOnce(&Laid) -> Result<R, String>,
) -> Result<R, String> {
    // an editor's formula is read as its field reads it, in display style; the layout sets an in-line one
    let display = opts.display_mode || editor;
    let tree = parse(latex, display)?;
    lay_out_tree(&tree, opts, editor, None, then)
}

/// Read a formula as the layout reads it (custom symbols expanded); an mhchem error fails it.
fn parse(latex: &str, display: bool) -> Result<Tree, String> {
    let expanded = match EXPAND.with(|e| e.borrow().clone()) {
        Some(f) => f(latex),
        None => latex.to_string(),
    };
    let parse_options = ParseOptions {
        default_mode: if display {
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
    Ok(tree)
}

/// Read a formula as an editor's field reads it (display style; the layout decides in-line or display).
pub fn parse_for_editor(latex: &str) -> Result<Tree, String> {
    parse(latex, true)
}

fn lay_out_tree<R>(
    tree: &Tree,
    opts: &EngineSvgOptions,
    editor: bool,
    fonts: Option<&crate::fonts::Fonts>,
    then: impl FnOnce(&Laid) -> Result<R, String>,
) -> Result<R, String> {
    // the root's body, its `first` atom included (as the original's root.body); a root environment is itself
    let atoms: Vec<AtomId> = if tree.atom(tree.root).is_root && !tree.is(tree.root, AtomType::Root)
    {
        vec![tree.root]
    } else {
        tree.branch(tree.root, BranchName::Body)
            .cloned()
            .unwrap_or_default()
    };
    let eng_cell = engine(opts.letter)?;
    let mut eng = eng_cell.borrow_mut();
    eng.set_spacing(opts.spacing.as_ref());
    *eng.fallback_family.borrow_mut() = opts.chinese.family(MACOS.with(|m| m.get())).to_string();
    // (set for every layout: an editor layout's settings never reach a picture)
    eng.env.editor_bin_spacing = editor;
    *eng.env.atom_scales.borrow_mut() = editor.then(HashMap::new);
    let eng = &*eng;
    let mut adapter = Adapter::new(eng, tree);
    adapter.editor = editor;
    adapter.fonts = fonts;
    let mut mlist = adapter.formula(&atoms, opts.display_mode);
    let hl = Typesetter::new(&eng.env).mlist_to_hlist(&mut mlist, crate::noads::TEXT_STYLE, false);
    let scales = eng.env.atom_scales.borrow().clone();
    let hl = hl?;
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
    // what the engine could not typeset: unknown commands, raw LaTeX (a picture refuses them; the editor shows them)
    let mut unknown: Vec<String> = Vec::new();
    each_atom(tree, &atoms, &mut |a| {
        let at = tree.atom(a);
        let name = match at.type_ {
            Some(AtomType::Latex) => at.value.clone().unwrap_or_default(),
            Some(AtomType::Error) if !adapter.recorded(&at.command) => {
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
    if !editor && !unknown.is_empty() {
        let first: Vec<&str> = unknown.iter().take(5).map(String::as_str).collect();
        return Err(format!("Unsupported LaTeX: {}", first.join(", ")));
    }
    then(&Laid {
        tree,
        adapter: &adapter,
        b: &b,
        ship: &ship,
        scales,
    })
}

/// Lay out `latex` as `render_engine_svg` does and return what it draws, for a window to draw. The same errors.
pub fn layout_view(latex: &str, opts: &EngineSvgOptions) -> Result<View, String> {
    with_layout(latex, opts, |l| drawing(l, opts))
}

/// Shape system text with the supplied fonts before TeX packs it. Each text item retains
/// its exact run for consumers that draw or export outlines, without consulting a window.
/// Missing glyphs are an error, even if other characters in the formula are visible.
pub fn layout_with_fonts(
    latex: &str,
    opts: &EngineSvgOptions,
    fonts: &crate::fonts::Fonts,
) -> Result<View, String> {
    let tree = parse(latex, opts.display_mode)?;
    lay_out_tree(&tree, opts, false, Some(fonts), |l| drawing(l, opts))
}

fn drawing(l: &Laid, opts: &EngineSvgOptions) -> Result<View, String> {
    let parts = Parts::of(l, opts);
    let glyphs = |tfm: &str| data::glyph_table(parts.ntx, tfm);
    let view = view_of(
        l.b,
        l.ship,
        &ViewOptions {
            px_per_em: opts.font_size_px,
            glyphs: &glyphs,
            atom_color: Some(&parts.atom_color),
            hide_glyph: Some(&parts.hide),
            ovals: &parts.ovals,
            color: Some(&opts.color),
        },
    );
    missing_outlines(&view.missing)?;
    Ok(view)
}

fn missing_outlines(missing: &[String]) -> Result<(), String> {
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "TexType has no outlines for the fonts {}.",
            missing.join(", ")
        ))
    }
}

/// What a drawing of a laid-out formula needs besides its glyphs: the atoms' colours, the hidden glyphs
/// (placeholders), the contour ovals over the integral signs of \oiiint atoms.
struct Parts<'l> {
    ntx: bool,
    atom_color: Box<dyn Fn(Tag) -> Option<String> + 'l>,
    hide: Box<dyn Fn(Tag) -> bool + 'l>,
    ovals: Vec<Oval>,
}

impl<'l> Parts<'l> {
    fn of(l: &'l Laid, opts: &EngineSvgOptions) -> Parts<'l> {
        let (tree, adapter, ship) = (l.tree, l.adapter, l.ship);
        let atom_of =
            move |tag: Tag| Adapter::tag_atom(tag).filter(|a| (a.0 as usize) < tree.atoms.len());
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
        Parts {
            ntx: opts.letter == LetterFont::Times,
            atom_color: Box::new(move |tag: Tag| {
                atom_of(tag).and_then(|a| tree.atom(a).style.str("color").map(str::to_string))
            }),
            hide: Box::new(move |tag: Tag| {
                atom_of(tag).is_some_and(|a| tree.is(a, AtomType::Placeholder))
            }),
            ovals,
        }
    }
}

/// Draw a laid-out formula as SVG.
fn draw(l: &Laid, opts: &EngineSvgOptions) -> Result<SvgFormula, String> {
    let parts = Parts::of(l, opts);
    let glyphs = |tfm: &str| data::glyph_table(parts.ntx, tfm);
    let svg = formula_svg_body(
        l.b,
        l.ship,
        &SvgOptions {
            px_per_em: opts.font_size_px,
            glyphs: &glyphs,
            color: Some(opts.color.clone()),
            atom_color: Some(&parts.atom_color),
            hide_glyph: Some(&parts.hide),
            ovals: parts.ovals,
            overlays: Vec::new(),
            id_prefix: opts.id_prefix.clone(),
        },
    );
    missing_outlines(&svg.missing)?;
    Ok(svg)
}
