//! Color names and expressions (xcolor's, dvips', MathLive's palette) as CSS colors.
//! Ported from ui/kernel/src/kernel/core/color.ts.

use super::js::{parse_int, round, trim};

pub const MATHEMATICA_COLORS: &[(&str, &str)] = &[
    ("m0", "#3F3D99"),
    ("m1", "#993D71"),
    ("m2", "#998B3D"),
    ("m3", "#3D9956"),
    ("m4", "#3D5A99"),
    ("m5", "#993D90"),
    ("m6", "#996D3D"),
    ("m7", "#43993D"),
    ("m8", "#3D7999"),
    ("m9", "#843D99"),
];

pub const MATLAB_COLORS: &[(&str, &str)] = &[
    ("blue", "#0072BD"),
    ("orange", "#D95319"),
    ("yellow", "#EDB120"),
    ("purple", "#7E2F8E"),
    ("green", "#77AC30"),
    ("cyan", "#4DBEEE"),
    ("red", "#A2142F"),
];

pub const BACKGROUND_COLORS: &[(&str, &str)] = &[
    ("red", "#fbbbb6"),
    ("orange", "#ffe0c2"),
    ("yellow", "#fff1c2"),
    ("lime", "#d0e8b9"),
    ("green", "#bceac4"),
    ("teal", "#b9f1f1"),
    ("cyan", "#b8e5c9"),
    ("blue", "#b6d9fb"),
    ("indigo", "#d1c2f0"),
    ("purple", "#e3baf8"),
    ("magenta", "#f9c8e0"),
    ("black", "#353535"),
    ("dark-grey", "#8C8C8C"),
    ("grey", "#D0D0D0"),
    ("light-grey", "#F0F0F0"),
    ("white", "#ffffff"),
];

pub const FOREGROUND_COLORS: &[(&str, &str)] = &[
    ("red", "#d7170b"),
    ("orange", "#fe8a2b"),
    ("yellow", "#ffc02b"),
    ("lime", "#63b215"),
    ("green", "#21ba3a"),
    ("teal", "#17cfcf"),
    ("cyan", "#13a7ec"),
    ("blue", "#0d80f2"),
    ("indigo", "#63c"),
    ("purple", "#a219e6"),
    ("magenta", "#eb4799"),
    ("black", "#000"),
    ("dark-grey", "#666"),
    ("grey", "#A6A6A6"),
    ("light-grey", "#d4d5d2"),
    ("white", "#ffffff"),
];

pub const DVIPS_TO_CHROMATIC: &[(&str, &str)] = &[
    ("Red", "red"),
    ("Orange", "orange"),
    ("Yellow", "yellow"),
    ("LimeGreen", "lime"),
    ("Green", "green"),
    ("TealBlue", "teal"),
    ("Blue", "blue"),
    ("Violet", "indigo"),
    ("Purple", "purple"),
    ("Magenta", "magenta"),
    ("Black", "black"),
    ("Gray", "grey"),
    ("White", "white"),
];

pub const DVIPS_COLORS: &[(&str, &str)] = &[
    ("Apricot", "#FBB982"),
    ("Aquamarine", "#00B5BE"),
    ("Bittersweet", "#C04F17"),
    ("Black", "#221E1F"),
    ("Blue", "#2D2F92"),
    ("BlueGreen", "#00B3B8"),
    ("BlueViolet", "#473992"),
    ("BrickRed", "#B6321C"),
    ("Brown", "#792500"),
    ("BurntOrange", "#F7921D"),
    ("CadetBlue", "#74729A"),
    ("CarnationPink", "#F282B4"),
    ("Cerulean", "#00A2E3"),
    ("CornflowerBlue", "#41B0E4"),
    ("Cyan", "#00AEEF"),
    ("Dandelion", "#FDBC42"),
    ("DarkOrchid", "#A4538A"),
    ("Emerald", "#00A99D"),
    ("ForestGreen", "#009B55"),
    ("Fuchsia", "#8C368C"),
    ("Goldenrod", "#FFDF42"),
    ("Gray", "#949698"),
    ("Green", "#00A64F"),
    ("GreenYellow", "#DFE674"),
    ("JungleGreen", "#00A99A"),
    ("Lavender", "#F49EC4"),
    ("Limegreen", "#8DC73E"),
    ("Magenta", "#EC008C"),
    ("Mahogany", "#A9341F"),
    ("Maroon", "#AF3235"),
    ("Melon", "#F89E7B"),
    ("MidnightBlue", "#006795"),
    ("Mulberry", "#A93C93"),
    ("NavyBlue", "#006EB8"),
    ("OliveGreen", "#3C8031"),
    ("Orange", "#F58137"),
    ("OrangeRed", "#ED135A"),
    ("Orchid", "#AF72B0"),
    ("Peach", "#F7965A"),
    ("Periwinkle", "#7977B8"),
    ("PineGreen", "#008B72"),
    ("Plum", "#92268F"),
    ("ProcessBlue", "#00B0F0"),
    ("Purple", "#99479B"),
    ("RawSienna", "#974006"),
    ("Red", "#ED1B23"),
    ("RedOrange", "#F26035"),
    ("RedViolet", "#A1246B"),
    ("Rhodamine", "#EF559F"),
    ("RoyalBlue", "#0071BC"),
    ("RoyalPurple", "#613F99"),
    ("RubineRed", "#ED017D"),
    ("Salmon", "#F69289"),
    ("SeaGreen", "#3FBC9D"),
    ("Sepia", "#671800"),
    ("SkyBlue", "#46C5DD"),
    ("SpringGreen", "#C6DC67"),
    ("Tan", "#DA9D76"),
    ("TealBlue", "#00AEB3"),
    ("Thistle", "#D883B7"),
    ("Turquoise", "#00B4CE"),
    ("Violet", "#58429B"),
    ("VioletRed", "#EF58A0"),
    ("White", "#FFFFFF"),
    ("WildStrawberry", "#EE2967"),
    ("Yellow", "#FFF200"),
    ("YellowGreen", "#98CC70"),
    ("YellowOrange", "#FAA21A"),
];

pub const XCOLOR_COLORS: &[(&str, [f64; 3])] = &[
    ("red", [1.0, 0.0, 0.0]),
    ("green", [0.0, 1.0, 0.0]),
    ("blue", [0.0, 0.0, 1.0]),
    ("brown", [0.75, 0.5, 0.25]),
    ("lime", [0.75, 1.0, 0.0]),
    ("orange", [1.0, 0.5, 0.0]),
    ("pink", [1.0, 0.75, 0.75]),
    ("purple", [0.75, 0.0, 0.25]),
    ("teal", [0.0, 0.5, 0.5]),
    ("violet", [0.5, 0.0, 0.5]),
    ("cyan", [0.0, 1.0, 1.0]),
    ("magenta", [1.0, 0.0, 1.0]),
    ("yellow", [1.0, 1.0, 0.0]),
    ("olive", [0.5, 0.5, 0.0]),
    ("black", [0.0, 0.0, 0.0]),
    ("darkgray", [0.25, 0.25, 0.25]),
    ("gray", [0.5, 0.5, 0.5]),
    ("lightgray", [0.75, 0.75, 0.75]),
    ("white", [1.0, 1.0, 1.0]),
];

pub const XCOLOR_DVIPSNAMES: &[(&str, [f64; 4])] = &[
    ("GreenYellow", [0.15, 0.0, 0.69, 0.0]),
    ("Yellow", [0.0, 0.0, 1.0, 0.0]),
    ("Goldenrod", [0.0, 0.10, 0.84, 0.0]),
    ("Dandelion", [0.0, 0.29, 0.84, 0.0]),
    ("Apricot", [0.0, 0.32, 0.52, 0.0]),
    ("Peach", [0.0, 0.50, 0.70, 0.0]),
    ("Melon", [0.0, 0.46, 0.50, 0.0]),
    ("YellowOrange", [0.0, 0.42, 1.0, 0.0]),
    ("Orange", [0.0, 0.61, 0.87, 0.0]),
    ("BurntOrange", [0.0, 0.51, 1.0, 0.0]),
    ("Bittersweet", [0.0, 0.75, 1.0, 0.24]),
    ("RedOrange", [0.0, 0.77, 0.87, 0.0]),
    ("Mahogany", [0.0, 0.85, 0.87, 0.35]),
    ("Maroon", [0.0, 0.87, 0.68, 0.32]),
    ("BrickRed", [0.0, 0.89, 0.94, 0.28]),
    ("Red", [0.0, 1.0, 1.0, 0.0]),
    ("OrangeRed", [0.0, 1.0, 0.50, 0.0]),
    ("RubineRed", [0.0, 1.0, 0.13, 0.0]),
    ("WildStrawberry", [0.0, 0.96, 0.39, 0.0]),
    ("Salmon", [0.0, 0.53, 0.38, 0.0]),
    ("CarnationPink", [0.0, 0.63, 0.0, 0.0]),
    ("Magenta", [0.0, 1.0, 0.0, 0.0]),
    ("VioletRed", [0.0, 0.81, 0.0, 0.0]),
    ("Rhodamine", [0.0, 0.82, 0.0, 0.0]),
    ("Mulberry", [0.34, 0.90, 0.0, 0.02]),
    ("RedViolet", [0.07, 0.90, 0.0, 0.34]),
    ("Fuchsia", [0.47, 0.91, 0.0, 0.08]),
    ("Lavender", [0.0, 0.48, 0.0, 0.0]),
    ("Thistle", [0.12, 0.59, 0.0, 0.0]),
    ("Orchid", [0.32, 0.64, 0.0, 0.0]),
    ("DarkOrchid", [0.40, 0.80, 0.20, 0.0]),
    ("Purple", [0.45, 0.86, 0.0, 0.0]),
    ("Plum", [0.50, 1.0, 0.0, 0.0]),
    ("Violet", [0.79, 0.88, 0.0, 0.0]),
    ("RoyalPurple", [0.75, 0.90, 0.0, 0.0]),
    ("BlueViolet", [0.86, 0.91, 0.0, 0.04]),
    ("Periwinkle", [0.57, 0.55, 0.0, 0.0]),
    ("CadetBlue", [0.62, 0.57, 0.23, 0.0]),
    ("CornflowerBlue", [0.65, 0.13, 0.0, 0.0]),
    ("MidnightBlue", [0.98, 0.13, 0.0, 0.43]),
    ("NavyBlue", [0.94, 0.54, 0.0, 0.0]),
    ("RoyalBlue", [1.0, 0.50, 0.0, 0.0]),
    ("Blue", [1.0, 1.0, 0.0, 0.0]),
    ("Cerulean", [0.94, 0.11, 0.0, 0.0]),
    ("Cyan", [1.0, 0.0, 0.0, 0.0]),
    ("ProcessBlue", [0.96, 0.0, 0.0, 0.0]),
    ("SkyBlue", [0.62, 0.0, 0.12, 0.0]),
    ("Turquoise", [0.85, 0.0, 0.20, 0.0]),
    ("TealBlue", [0.86, 0.0, 0.34, 0.02]),
    ("Aquamarine", [0.82, 0.0, 0.30, 0.0]),
    ("BlueGreen", [0.85, 0.0, 0.33, 0.0]),
    ("Emerald", [1.0, 0.0, 0.50, 0.0]),
    ("JungleGreen", [0.99, 0.0, 0.52, 0.0]),
    ("SeaGreen", [0.69, 0.0, 0.50, 0.0]),
    ("Green", [1.0, 0.0, 1.0, 0.0]),
    ("ForestGreen", [0.91, 0.0, 0.88, 0.12]),
    ("PineGreen", [0.92, 0.0, 0.59, 0.25]),
    ("LimeGreen", [0.50, 0.0, 1.0, 0.0]),
    ("YellowGreen", [0.44, 0.0, 0.74, 0.0]),
    ("SpringGreen", [0.26, 0.0, 0.76, 0.0]),
    ("OliveGreen", [0.64, 0.0, 0.95, 0.40]),
    ("RawSienna", [0.0, 0.72, 1.0, 0.45]),
    ("Sepia", [0.0, 0.83, 1.0, 0.70]),
    ("Brown", [0.0, 0.81, 1.0, 0.60]),
    ("Tan", [0.14, 0.42, 0.56, 0.0]),
    ("Gray", [0.0, 0.0, 0.0, 0.50]),
    ("Black", [0.0, 0.0, 0.0, 1.0]),
    ("White", [0.0, 0.0, 0.0, 0.0]),
];

fn lookup<'a>(table: &'a [(&str, &str)], key: &str) -> Option<&'a str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// An xcolor name (case-sensitive) as rgb in [0, 1]; dvipsnames' cmyk converted as xcolor does.
fn xcolor_rgb(name: &str) -> Option<[f64; 3]> {
    if let Some((_, rgb)) = XCOLOR_COLORS.iter().find(|(k, _)| *k == name) {
        return Some(*rgb);
    }
    let (_, [c, m, y, k]) = XCOLOR_DVIPSNAMES.iter().find(|(n, _)| *n == name)?;
    Some([
        1.0 - (c + k).min(1.0),
        1.0 - (m + k).min(1.0),
        1.0 - (y + k).min(1.0),
    ])
}

/// `Math.max` / `Math.min` (NaN wins).
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

fn hex2(v: f64) -> String {
    if v.is_nan() {
        return "aN".into();
    }
    let s = format!("00{:x}", round(v) as i64);
    s[s.len() - 2..].to_string()
}

fn hex_digits(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `rgb(r, g, b)` (case-insensitive) as three integers.
fn rgb_functional(color: &str) -> Option<[f64; 3]> {
    let lower = color.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("rgb")?
        .trim_start_matches(char::is_whitespace);
    let rest = rest.strip_prefix('(')?.strip_suffix(')')?;
    let parts: Vec<&str> = rest.split(',').collect();
    if parts.len() != 3 {
        return None;
    }
    let mut out = [0.0; 3];
    for (i, p) in parts.iter().enumerate() {
        let p = p.trim_matches(char::is_whitespace);
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out[i] = parse_int(p, 10);
    }
    Some(out)
}

/// A color expression as `#rrggbb` (color.ts defaultColorMap): names, `#rgb`, `#rrggbb`, `rgb(...)`, xcolor
/// mixes (`blue!20!black`) and complements (`-red`).
pub fn default_color_map(s: &str) -> Option<String> {
    let mut spec: Vec<String> = s.split('!').map(str::to_string).collect();
    let (mut red, mut green, mut blue) = (255.0f64, 255.0f64, 255.0f64);
    let (mut base_red, mut base_green, mut base_blue) = (f64::NAN, f64::NAN, f64::NAN);
    let mut mix = -1.0f64;
    let complementary = spec[0].starts_with('-');
    if complementary {
        spec[0] = spec[0][1..].to_string();
    }
    let mut i = 0;
    while i < spec.len() {
        base_red = red;
        base_green = green;
        base_blue = blue;
        let trimmed = trim(&spec[i]).to_string();
        let name_len = trimmed
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'-')
            .count();
        let color_name = (name_len > 0).then(|| trimmed[..name_len].to_string());
        let xcolor = color_name.as_ref().and_then(|_| xcolor_rgb(&trimmed));
        let color = if let Some(rgb) = xcolor {
            format!(
                "#{}{}{}",
                hex2(rgb[0] * 255.0),
                hex2(rgb[1] * 255.0),
                hex2(rgb[2] * 255.0)
            )
        } else if let Some(name) = &color_name {
            let lc = name.to_lowercase();
            lookup(FOREGROUND_COLORS, &lc)
                .or_else(|| {
                    lookup(DVIPS_TO_CHROMATIC, name).and_then(|c| lookup(FOREGROUND_COLORS, c))
                })
                .or_else(|| lookup(MATLAB_COLORS, name))
                .or_else(|| lookup(DVIPS_COLORS, name))
                .or_else(|| lookup(MATHEMATICA_COLORS, name))
                .map(str::to_string)
                .unwrap_or_else(|| trimmed.clone())
        } else {
            trimmed.clone()
        };
        let hex = color.strip_prefix('#');
        if let Some(h) = hex.filter(|h| hex_digits(h, 6)) {
            red = js_max(0.0, js_min(255.0, parse_int(&h[0..2], 16)));
            green = js_max(0.0, js_min(255.0, parse_int(&h[2..4], 16)));
            blue = js_max(0.0, js_min(255.0, parse_int(&h[4..6], 16)));
        } else if let Some(h) = hex.filter(|h| hex_digits(h, 3)) {
            let d = |k: usize| parse_int(&h[k..k + 1], 16);
            red = js_max(0.0, js_min(255.0, d(0) * 16.0 + d(0)));
            green = js_max(0.0, js_min(255.0, d(1) * 16.0 + d(1)));
            blue = js_max(0.0, js_min(255.0, d(2) * 16.0 + d(2)));
        } else if let Some([r, g, b]) = rgb_functional(&color) {
            red = js_max(0.0, js_min(255.0, r));
            green = js_max(0.0, js_min(255.0, g));
            blue = js_max(0.0, js_min(255.0, b));
        } else {
            return None;
        }
        if mix >= 0.0 {
            red = (1.0 - mix) * red + mix * base_red;
            green = (1.0 - mix) * green + mix * base_green;
            blue = (1.0 - mix) * blue + mix * base_blue;
            mix = -1.0;
        }
        if i + 1 < spec.len() {
            i += 1;
            mix = js_max(0.0, js_min(100.0, parse_int(&spec[i], 10))) / 100.0;
        }
        i += 1;
    }
    if mix >= 0.0 {
        red = mix * red + (1.0 - mix) * base_red;
        green = mix * green + (1.0 - mix) * base_green;
        blue = mix * blue + (1.0 - mix) * base_blue;
    }
    if complementary {
        red = 255.0 - red;
        green = 255.0 - green;
        blue = 255.0 - blue;
    }
    Some(format!("#{}{}{}", hex2(red), hex2(green), hex2(blue)))
}

/// A background color expression as `#rrggbb` (color.ts defaultBackgroundColorMap).
pub fn default_background_color_map(s: &str) -> Option<String> {
    let s = trim(s);
    let first = s.split('!').next().unwrap_or("");
    if xcolor_rgb(trim(first.trim_start_matches('-'))).is_some() {
        return default_color_map(s);
    }
    lookup(BACKGROUND_COLORS, &s.to_lowercase())
        .or_else(|| lookup(DVIPS_TO_CHROMATIC, s).and_then(|c| lookup(BACKGROUND_COLORS, c)))
        .map(str::to_string)
        .or_else(|| default_color_map(s))
}

/// A colour in one of xcolor's models (`rgb`, `RGB`, `HTML`, `gray`, `cmyk`, `cmy`) as `#rrggbb`; None for a model
/// or a specification it cannot read.
pub fn model_color(model: &str, spec: &str) -> Option<String> {
    let numbers = || -> Option<Vec<f64>> {
        spec.split(|c: char| c == ',' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .map(|p| p.parse::<f64>().ok())
            .collect()
    };
    let unit = |v: f64| v.clamp(0.0, 1.0);
    let rgb: [f64; 3] = match model {
        "rgb" => match numbers()?.as_slice() {
            [r, g, b] => [unit(*r), unit(*g), unit(*b)],
            _ => return None,
        },
        "RGB" => match numbers()?.as_slice() {
            [r, g, b] => [unit(r / 255.0), unit(g / 255.0), unit(b / 255.0)],
            _ => return None,
        },
        "HTML" => {
            let hex = spec.trim();
            if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let part = |i: usize| {
                u8::from_str_radix(&hex[i..i + 2], 16)
                    .ok()
                    .map(|v| f64::from(v) / 255.0)
            };
            [part(0)?, part(2)?, part(4)?]
        }
        "gray" => match numbers()?.as_slice() {
            [g] => [unit(*g); 3],
            _ => return None,
        },
        "cmyk" => match numbers()?.as_slice() {
            [c, m, y, k] => [
                unit((1.0 - c) * (1.0 - k)),
                unit((1.0 - m) * (1.0 - k)),
                unit((1.0 - y) * (1.0 - k)),
            ],
            _ => return None,
        },
        "cmy" => match numbers()?.as_slice() {
            [c, m, y] => [unit(1.0 - c), unit(1.0 - m), unit(1.0 - y)],
            _ => return None,
        },
        _ => return None,
    };
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        (rgb[0] * 255.0).round() as u8,
        (rgb[1] * 255.0).round() as u8,
        (rgb[2] * 255.0).round() as u8
    ))
}
