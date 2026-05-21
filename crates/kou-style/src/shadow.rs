//! `box-shadow`.

use crate::color::Color;
use crate::dimension::Dimension;

#[derive(Clone, Debug, PartialEq)]
pub struct BoxShadow {
    pub x: Dimension,
    pub y: Dimension,
    pub blur: Dimension,
    pub spread: Dimension,
    pub color: Color,
    pub inset: bool,
}
