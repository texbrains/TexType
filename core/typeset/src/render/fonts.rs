//! The formula fonts: the letter font (the engine profile: Computer Modern or newtx) and the Chinese font of the
//! characters the TeX fonts lack. Ported from ui/kernel/src/render/fonts.ts (the parts the pictures use).

/// The math font: "katex" (LaTeX's Computer Modern) or "times" (newtxtext + newtxmath).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LetterFont {
    #[default]
    Katex,
    Times,
}

impl LetterFont {
    pub fn parse(s: &str) -> Option<LetterFont> {
        match s {
            "katex" => Some(LetterFont::Katex),
            "times" => Some(LetterFont::Times),
            _ => None,
        }
    }
}

const NOTO_SANS: &str = r#""Noto Sans SC", "Noto Sans CJK SC", "Noto Sans", "PingFang SC", "Microsoft YaHei", "DejaVu Sans", sans-serif"#;

/// The font of Chinese characters in formulas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChineseFont {
    #[default]
    System,
    NotoSans,
    Pingfang,
    Songti,
    Kaiti,
    Heiti,
}

impl ChineseFont {
    pub fn parse(s: &str) -> Option<ChineseFont> {
        match s {
            "system" => Some(ChineseFont::System),
            "noto-sans" => Some(ChineseFont::NotoSans),
            "pingfang" => Some(ChineseFont::Pingfang),
            "songti" => Some(ChineseFont::Songti),
            "kaiti" => Some(ChineseFont::Kaiti),
            "heiti" => Some(ChineseFont::Heiti),
            _ => None,
        }
    }

    /// The CSS family list the pictures name for the font (the system's own fonts first).
    pub fn family(self, macos: bool) -> &'static str {
        if macos {
            match self {
                ChineseFont::System => {
                    "-apple-system, BlinkMacSystemFont, \"PingFang SC\", \"Hiragino Sans GB\", \"Noto Sans CJK SC\", \"Microsoft YaHei\", sans-serif"
                }
                ChineseFont::NotoSans => NOTO_SANS,
                ChineseFont::Pingfang => {
                    "\"PingFang SC\", \"Hiragino Sans GB\", \"Noto Sans CJK SC\", \"Microsoft YaHei\", sans-serif"
                }
                ChineseFont::Songti => "\"Songti SC\", STSong, SimSun, \"Songti TC\", serif",
                ChineseFont::Kaiti => "\"Kaiti SC\", STKaiti, KaiTi, \"KaiTi_GB2312\", serif",
                ChineseFont::Heiti => "\"Heiti SC\", STHeiti, \"PingFang SC\", \"Microsoft YaHei\", sans-serif",
            }
        } else {
            match self {
                ChineseFont::System => {
                    "\"Microsoft YaHei\", \"Microsoft JhengHei\", \"Noto Sans CJK SC\", \"PingFang SC\", sans-serif"
                }
                ChineseFont::NotoSans => NOTO_SANS,
                ChineseFont::Pingfang => "\"PingFang SC\", \"Microsoft YaHei\", \"Noto Sans CJK SC\", sans-serif",
                ChineseFont::Songti => "SimSun, NSimSun, \"Songti SC\", STSong, serif",
                ChineseFont::Kaiti => "KaiTi, \"KaiTi_GB2312\", \"Kaiti SC\", STKaiti, serif",
                ChineseFont::Heiti => "SimHei, \"Microsoft YaHei\", \"Heiti SC\", STHeiti, sans-serif",
            }
        }
    }
}
