//! `background:` — colour, gradients, images, layering.

use crate::color::Color;
use crate::dimension::Dimension;
use crate::transform::Angle;

/// Top-level value of the `background` shorthand.
///
/// Multiple layers stack via [`Style::background_image`]
/// ([`BackgroundLayer`]); this shorthand is the convenience case.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Background {
    #[default]
    None,
    Color(Color),
    LinearGradient(LinearGradient),
    RadialGradient(RadialGradient),
    ConicGradient(ConicGradient),
    Image {
        url: String,
        repeat: BackgroundRepeat,
        size: BackgroundSize,
        position: BackgroundPosition,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    pub angle: Angle,
    pub stops: Vec<ColorStop>,
    pub repeating: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum GradientShape {
    #[default]
    Ellipse,
    Circle,
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum GradientSize {
    #[default]
    FarthestCorner,
    ClosestSide,
    ClosestCorner,
    FarthestSide,
    Explicit(Dimension, Dimension),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RadialGradient {
    pub shape: GradientShape,
    pub size: GradientSize,
    pub position: BackgroundPosition,
    pub stops: Vec<ColorStop>,
    pub repeating: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConicGradient {
    pub from_angle: Angle,
    pub at_position: BackgroundPosition,
    pub stops: Vec<ColorStop>,
    pub repeating: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorStop {
    pub color: Color,
    pub position: Option<Dimension>,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BackgroundRepeat {
    #[default]
    Repeat,
    NoRepeat,
    RepeatX,
    RepeatY,
    Round,
    Space,
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BackgroundSize {
    #[default]
    Auto,
    Cover,
    Contain,
    Length {
        width: Option<Dimension>,
        height: Option<Dimension>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundPosition {
    pub x: Dimension,
    pub y: Dimension,
}

impl Default for BackgroundPosition {
    fn default() -> Self {
        Self {
            x: Dimension::Percent(0.0),
            y: Dimension::Percent(0.0),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BackgroundAttachment {
    #[default]
    Scroll,
    Fixed,
    Local,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BackgroundClip {
    #[default]
    BorderBox,
    PaddingBox,
    ContentBox,
    Text,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct BackgroundLayer {
    pub background: Background,
    pub repeat: BackgroundRepeat,
    pub size: BackgroundSize,
    pub position: BackgroundPosition,
    pub attachment: BackgroundAttachment,
    pub clip: BackgroundClip,
    pub origin: BackgroundClip,
    pub blend: BlendMode,
}
