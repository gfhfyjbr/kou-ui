//! Transform functions and supporting types.

use crate::dimension::Dimension;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum AngleValue {
    Deg(f32),
    Rad(f32),
    Grad(f32),
    Turn(f32),
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Angle(pub AngleValue);

impl Default for Angle {
    fn default() -> Self {
        Self(AngleValue::Deg(0.0))
    }
}

impl Angle {
    pub const fn deg(v: f32) -> Self {
        Self(AngleValue::Deg(v))
    }
    pub const fn rad(v: f32) -> Self {
        Self(AngleValue::Rad(v))
    }
    pub const fn turn(v: f32) -> Self {
        Self(AngleValue::Turn(v))
    }

    pub fn to_degrees(self) -> f32 {
        match self.0 {
            AngleValue::Deg(v) => v,
            AngleValue::Rad(v) => v.to_degrees(),
            AngleValue::Grad(v) => v * 360.0 / 400.0,
            AngleValue::Turn(v) => v * 360.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum TransformFunction {
    Translate(Dimension, Dimension),
    Translate3d(Dimension, Dimension, Dimension),
    TranslateX(Dimension),
    TranslateY(Dimension),
    TranslateZ(Dimension),
    Scale(f32, f32),
    Scale3d(f32, f32, f32),
    ScaleX(f32),
    ScaleY(f32),
    ScaleZ(f32),
    Rotate(Angle),
    Rotate3d(f32, f32, f32, Angle),
    RotateX(Angle),
    RotateY(Angle),
    RotateZ(Angle),
    Skew(Angle, Angle),
    SkewX(Angle),
    SkewY(Angle),
    Matrix([f32; 6]),
    Matrix3d([f32; 16]),
    Perspective(Dimension),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransformOrigin {
    pub x: Dimension,
    pub y: Dimension,
    pub z: Dimension,
}

impl Default for TransformOrigin {
    fn default() -> Self {
        Self {
            x: Dimension::Percent(50.0),
            y: Dimension::Percent(50.0),
            z: Dimension::Length(0.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PerspectiveOrigin {
    pub x: Dimension,
    pub y: Dimension,
}

impl Default for PerspectiveOrigin {
    fn default() -> Self {
        Self {
            x: Dimension::Percent(50.0),
            y: Dimension::Percent(50.0),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BackfaceVisibility {
    #[default]
    Visible,
    Hidden,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TransformStyle {
    #[default]
    Flat,
    Preserve3d,
}
