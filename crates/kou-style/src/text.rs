//! Typography enums and text-decoration / shadow structs.

use bitflags::bitflags;

use crate::color::Color;
use crate::dimension::Dimension;

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum FontWeight {
    Thin,        // 100
    ExtraLight,  // 200
    Light,       // 300
    #[default]
    Normal,      // 400
    Medium,      // 500
    SemiBold,    // 600
    Bold,        // 700
    ExtraBold,   // 800
    Black,       // 900
    ExtraBlack,  // 950
    Weight(u16),
    Bolder,
    Lighter,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
    Oblique,
    ObliqueAngle(f32),
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum FontStretch {
    UltraCondensed,
    ExtraCondensed,
    Condensed,
    SemiCondensed,
    #[default]
    Normal,
    SemiExpanded,
    Expanded,
    ExtraExpanded,
    UltraExpanded,
    Percent(f32),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct FontFamilyList {
    pub families: Vec<String>,
}

impl FontFamilyList {
    pub fn new(families: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            families: families.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FontVariant;

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FontFeature;

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FontVariation;

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TextAlign {
    #[default]
    Start,
    End,
    Left,
    Right,
    Center,
    Justify,
    MatchParent,
    JustifyAll,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TextTransform {
    #[default]
    None,
    Capitalize,
    Uppercase,
    Lowercase,
    FullWidth,
    FullSizeKana,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TextWrap {
    #[default]
    Wrap,
    NoWrap,
    Balance,
    Pretty,
    Stable,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum WhiteSpace {
    #[default]
    Normal,
    NoWrap,
    Pre,
    PreWrap,
    PreLine,
    BreakSpaces,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum WordBreak {
    #[default]
    Normal,
    KeepAll,
    BreakAll,
    BreakWord,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum OverflowWrap {
    #[default]
    Normal,
    Anywhere,
    BreakWord,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Hyphens {
    #[default]
    Manual,
    None,
    Auto,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum WritingMode {
    #[default]
    HorizontalTb,
    VerticalRl,
    VerticalLr,
    SidewaysRl,
    SidewaysLr,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum UnicodeBidi {
    #[default]
    Normal,
    Embed,
    BidiOverride,
    Isolate,
    IsolateOverride,
    Plaintext,
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TextOverflow {
    #[default]
    Clip,
    Ellipsis,
    String(String),
}

bitflags! {
    #[derive(Copy, Clone, Debug, PartialEq, Default)]
    pub struct TextDecorationLine: u8 {
        const UNDERLINE     = 1 << 0;
        const OVERLINE      = 1 << 1;
        const LINE_THROUGH  = 1 << 2;
        const BLINK         = 1 << 3;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TextDecorationStyle {
    #[default]
    Solid,
    Double,
    Dotted,
    Dashed,
    Wavy,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TextDecoration {
    pub line: TextDecorationLine,
    pub style: TextDecorationStyle,
    pub color: Option<Color>,
    pub thickness: Option<Dimension>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum LineHeight {
    #[default]
    Normal,
    Number(f32),
    Length(Dimension),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextShadow {
    pub x: Dimension,
    pub y: Dimension,
    pub blur: Dimension,
    pub color: Color,
}
