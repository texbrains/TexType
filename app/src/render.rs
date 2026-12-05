//! Headless rendering for the add-ins with the formula engine (core/typeset): LaTeX to SVG, size and baseline, and
//! LaTeX to MathML for Word and MathType equations (read and checked as the pictures are).
//!
//! Owns: the engine's options and its measuring of installed fonts.
//! Limits: no Office formats (EMF, PNG and Word equations come from core/convert), no MathType pictures
//! (core/convert).

use anyhow::{anyhow, bail, Context, Result};
use convert::pictures::{svg_document, Pictures};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;
use typeset::render::{render_engine_svg, ChineseFont, EngineSvgOptions, LetterFont};

/// One formula to draw.
#[derive(Debug, Clone)]
pub struct RenderRequest {
    pub latex: String,
    pub display: bool,
    pub font_size_px: f64,
    pub color: String,
    pub fonts: FormulaFonts,
}

/// The fonts a formula is drawn with: the letter font (Computer Modern or Times) and the Chinese font.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FormulaFonts {
    pub letter: LetterFont,
    pub chinese: ChineseFont,
}

impl FormulaFonts {
    /// The fonts a style names (`fontProfile` "cm" or "ntx" and `cjkFont` of core/settings and core/formula-format);
    /// a name the engine does not know gets its default.
    pub fn of(font_profile: &str, cjk_font: &str) -> FormulaFonts {
        let letter = match font_profile {
            "cm" => LetterFont::Katex,
            "ntx" => LetterFont::Times,
            other => LetterFont::parse(other).unwrap_or_default(),
        };
        FormulaFonts {
            letter,
            chinese: ChineseFont::parse(cjk_font).unwrap_or_default(),
        }
    }
}

/// The picture: SVG `<defs>` and drawing in px around the formula's reference point (the left end of its
/// baseline), and how far it reaches left, right, above and below that point.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub body: String,
    pub left: f64,
    pub right: f64,
    pub ascent: f64,
    pub descent: f64,
}

/// The installed fonts, measured for the engine's text in system fonts (Chinese in `\text`); loaded once.
fn text_metrics() -> &'static convert::pictures::text_metrics::TextMetrics {
    static METRICS: OnceLock<convert::pictures::text_metrics::TextMetrics> = OnceLock::new();
    METRICS.get_or_init(convert::pictures::text_metrics::TextMetrics::system)
}

thread_local! {
    /// The engine on this thread measures with the installed fonts.
    static MEASURING: Cell<bool> = const { Cell::new(false) };
}

/// The engine on this thread measures text in system fonts (Chinese in `\text`) with the installed fonts, and names
/// fonts as the system does.
pub fn measure_installed_fonts() {
    if MEASURING.with(Cell::get) {
        return;
    }
    typeset::render::set_macos_font_names(cfg!(target_os = "macos"));
    typeset::render::set_native_measure(Some(Rc::new(|family: &str, text: &str, style: &str| {
        text_metrics()
            .measure(family, text, style)
            .map(|m| typeset::tfm::NativeMetrics {
                width: m.width,
                ascent: m.ascent,
                descent: m.descent,
                italic: m.italic,
                left: m.left,
            })
    })));
    MEASURING.with(|m| m.set(true));
}

/// The engine's options for `request`, its measuring of installed fonts set on this thread.
fn engine_options(request: &RenderRequest) -> EngineSvgOptions {
    measure_installed_fonts();
    EngineSvgOptions {
        display_mode: request.display,
        font_size_px: request.font_size_px,
        color: request.color.clone(),
        id_prefix: None,
        letter: request.fonts.letter,
        chinese: request.fonts.chinese,
        spacing: None,
    }
}

/// A formula in the pictures' default style (16 px, black) in `fonts`, as `app render` draws it.
fn default_request(latex: String, display: bool, fonts: FormulaFonts) -> RenderRequest {
    RenderRequest {
        latex,
        display,
        font_size_px: 16.0,
        color: "#000000".into(),
        fonts,
    }
}

/// Draws one formula with the formula engine, as the editor draws it.
pub fn render(request: &RenderRequest) -> Result<Rendered> {
    let svg = render_engine_svg(&request.latex, &engine_options(request))
        .map_err(|message| anyhow!(message))?;
    Ok(Rendered {
        body: svg.body,
        left: svg.left,
        right: svg.right,
        ascent: svg.ascent,
        descent: svg.descent,
    })
}

/// One formula as Presentation MathML for a Word or MathType equation, read with the options of its picture in
/// `fonts`; the engine's error when it cannot draw the formula.
pub fn mathml(latex: &str, display: bool, fonts: FormulaFonts) -> Result<String> {
    let request = default_request(latex.to_owned(), display, fonts);
    typeset::mathml::latex_to_mathml(latex, &engine_options(&request))
        .map_err(|message| anyhow!(message))
}

const USAGE: &str = "usage: app render <latex> [--display] [--times] [--emf <file>] [--png <file>]";

/// `app render <latex> [--display] [--times] [--emf <file>] [--png <file>]`: draws one formula with the formula
/// engine and prints it as an SVG file; with `--emf` or `--png` it also writes the previews a TexType OLE object holds.
pub fn command(args: &[String]) -> Result<bool> {
    if args.first().map(String::as_str) != Some("render") {
        return Ok(false);
    }
    let latex = args.get(1).context(USAGE)?.clone();
    let (mut display, mut times, mut emf, mut png) = (false, false, None, None);
    let mut options = args[2..].iter();
    while let Some(option) = options.next() {
        match option.as_str() {
            "--display" => display = true,
            "--times" => times = true,
            "--emf" => emf = Some(options.next().context(USAGE)?.clone()),
            "--png" => png = Some(options.next().context(USAGE)?.clone()),
            unknown => bail!("unknown option {unknown}\n{USAGE}"),
        }
    }
    let fonts = FormulaFonts {
        letter: if times {
            LetterFont::Times
        } else {
            LetterFont::Katex
        },
        ..FormulaFonts::default()
    };
    let request = default_request(latex, display, fonts);
    let r = render(&request)?;
    let svg = svg_document(&r.body, r.left, r.right, r.ascent, r.descent);
    println!("{svg}");
    if emf.is_some() || png.is_some() {
        let previews = Pictures::with_system_fonts()
            .previews(&svg, r.ascent as f32)
            .map_err(|error| anyhow!(error))?;
        if let Some(path) = &emf {
            std::fs::write(path, &previews.emf).with_context(|| format!("cannot write {path}"))?;
        }
        if let Some(path) = &png {
            std::fs::write(path, &previews.png).with_context(|| format!("cannot write {path}"))?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_follow_the_names_in_the_settings() {
        let defaults = settings::StyleDefaults::default();
        assert_eq!(
            FormulaFonts::of(&defaults.font_profile, &defaults.cjk_font),
            FormulaFonts::default()
        );
        assert_eq!(
            FormulaFonts::of("ntx", "kaiti"),
            FormulaFonts {
                letter: LetterFont::Times,
                chinese: ChineseFont::Kaiti
            }
        );
        assert_eq!(
            FormulaFonts::of("times", "songti").letter,
            LetterFont::Times
        );
        assert_eq!(FormulaFonts::of("", "?"), FormulaFonts::default());
    }

    #[test]
    fn the_fonts_reach_the_picture() {
        let draw = |font_profile| {
            let fonts = FormulaFonts::of(font_profile, "system");
            render(&default_request("x+1".into(), false, fonts))
                .unwrap()
                .body
        };
        assert_ne!(draw("cm"), draw("ntx"));
    }
}
