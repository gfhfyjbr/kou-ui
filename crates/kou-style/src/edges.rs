//! `Edges` — top/right/bottom/left rectangle of edge values.

use crate::dimension::{Dimension, DimensionAuto};

/// Four-sided generic edge values. Default parameter is [`Dimension`].
///
/// `Edges<f32>` is also offered as a backward-compat alias
/// ([`EdgesF32`]); legacy callers built `Edges` of bare `f32`s. The
/// renderer-side conversion lives in `kou-layout`.
#[derive(Clone, Debug, PartialEq)]
pub struct Edges<T = Dimension> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

impl<T: Default> Default for Edges<T> {
    fn default() -> Self {
        Self {
            top: T::default(),
            right: T::default(),
            bottom: T::default(),
            left: T::default(),
        }
    }
}

impl<T: Clone> Edges<T> {
    /// Same value on every side.
    pub fn all(v: T) -> Self {
        Self {
            top: v.clone(),
            right: v.clone(),
            bottom: v.clone(),
            left: v,
        }
    }

    /// Independent horizontal / vertical axes.
    pub fn axis(x: T, y: T) -> Self {
        Self {
            top: y.clone(),
            bottom: y,
            left: x.clone(),
            right: x,
        }
    }

    /// Horizontal axis only (left + right), other sides **zero**.
    ///
    /// Deliberately not `T::default()`: for [`Dimension`] /
    /// [`DimensionAuto`] the default is `Auto`, which for margins
    /// would silently auto-center the untouched axis.
    pub fn horizontal(h: T) -> Self
    where
        T: EdgeZero,
    {
        Self {
            top: T::edge_zero(),
            bottom: T::edge_zero(),
            left: h.clone(),
            right: h,
        }
    }

    /// Vertical axis only (top + bottom), other sides **zero**.
    ///
    /// See [`Edges::horizontal`] for why the unset sides are zero
    /// rather than `T::default()`.
    pub fn vertical(v: T) -> Self
    where
        T: EdgeZero,
    {
        Self {
            left: T::edge_zero(),
            right: T::edge_zero(),
            top: v.clone(),
            bottom: v,
        }
    }
}

/// The "unset side" filler used by [`Edges::horizontal`] /
/// [`Edges::vertical`].
///
/// `T::default()` is the wrong filler for the dimension types — their
/// `Default` is `Auto`, and an `Auto` margin on the untouched axis
/// vertically centers the box. This trait pins the filler to a true
/// "no offset" zero.
pub trait EdgeZero {
    /// The zero / "no offset" value for this edge type.
    fn edge_zero() -> Self;
}

impl EdgeZero for Dimension {
    fn edge_zero() -> Self {
        Dimension::Length(0.0)
    }
}

impl EdgeZero for DimensionAuto {
    fn edge_zero() -> Self {
        DimensionAuto::Value(Dimension::Length(0.0))
    }
}

impl EdgeZero for f32 {
    fn edge_zero() -> Self {
        0.0
    }
}

impl Edges<Dimension> {
    /// All-zero `Dimension::Length(0.0)` edges. Cheap default for
    /// padding/border where every side is "no offset".
    pub fn zero() -> Self {
        Self::all(Dimension::Length(0.0))
    }
}

impl Edges<f32> {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };
}

/// `Edges` whose entries each accept the `auto` keyword (margin, inset).
pub type EdgesAuto = Edges<DimensionAuto>;

/// Backward-compat alias for the legacy `Edges<f32>` shape.
pub type EdgesF32 = Edges<f32>;

impl From<Edges<f32>> for Edges<Dimension> {
    fn from(e: Edges<f32>) -> Self {
        Self {
            top: Dimension::Length(e.top),
            right: Dimension::Length(e.right),
            bottom: Dimension::Length(e.bottom),
            left: Dimension::Length(e.left),
        }
    }
}

/// `gap` shorthand for flex / grid: independent row and column gaps.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct GapSize {
    pub row: f32,
    pub column: f32,
}

impl GapSize {
    pub const ZERO: Self = Self {
        row: 0.0,
        column: 0.0,
    };

    pub fn all(v: f32) -> Self {
        Self { row: v, column: v }
    }
}
