//! `filter:` / `backdrop-filter:` functions.

use crate::color::Color;
use crate::dimension::Dimension;
use crate::transform::Angle;

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum FilterFunction {
    Blur(Dimension),
    Brightness(f32),
    Contrast(f32),
    DropShadow {
        x: Dimension,
        y: Dimension,
        blur: Dimension,
        color: Color,
    },
    Grayscale(f32),
    HueRotate(Angle),
    Invert(f32),
    Opacity(f32),
    Saturate(f32),
    Sepia(f32),
    Url(String),
}
