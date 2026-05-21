//! `Dimension` — CSS length / percentage / keyword.

/// A length value covering all major CSS units, plus computed forms.
///
/// Renderers translate this to their native length type. The TUI
/// renderer treats `Length`, `Px` and font-relative units as logical
/// pixels rounded to cells; viewport / container / `Calc` units are
/// currently flattened to `0` and will be wired up in later phases.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Dimension {
    // ── Absolute ──
    /// Length in logical pixels (TUI: rounded to cells). Synonym of `Px`.
    Length(f32),
    Px(f32),
    Pt(f32),
    Cm(f32),
    Mm(f32),
    In(f32),

    // ── Percentage ──
    /// Percentage of parent (`0.0..=100.0`).
    Percent(f32),

    // ── Font-relative ──
    Em(f32),
    Rem(f32),
    Ex(f32),
    Ch(f32),
    Lh(f32),
    Rlh(f32),

    // ── Viewport ──
    Vw(f32),
    Vh(f32),
    Vmin(f32),
    Vmax(f32),

    // ── Container query ──
    Cqw(f32),
    Cqh(f32),
    Cqi(f32),
    Cqb(f32),
    Cqmin(f32),
    Cqmax(f32),

    // ── Grid ──
    Fr(f32),

    // ── Keywords ──
    /// Let the layout engine decide.
    Auto,
    MinContent,
    MaxContent,
    FitContent,
    FitContentLimit(Box<Dimension>),
    Stretch,

    // ── Computed ──
    Calc(Box<CalcExpr>),
    Var(&'static str, Option<Box<Dimension>>),
}

impl Default for Dimension {
    fn default() -> Self {
        Self::Auto
    }
}

impl Dimension {
    /// Wrap an arbitrary `CalcExpr` into a computed dimension.
    pub fn calc(expr: CalcExpr) -> Self {
        Self::Calc(Box::new(expr))
    }

    /// `min(a, b)` — convenience over `Calc(CalcExpr::Min(...))`.
    pub fn min(a: Dimension, b: Dimension) -> Self {
        Self::calc(CalcExpr::Min(vec![CalcExpr::Value(a), CalcExpr::Value(b)]))
    }

    /// `max(a, b)` — convenience over `Calc(CalcExpr::Max(...))`.
    pub fn max(a: Dimension, b: Dimension) -> Self {
        Self::calc(CalcExpr::Max(vec![CalcExpr::Value(a), CalcExpr::Value(b)]))
    }

    /// `clamp(min, val, max)` — convenience over `Calc(CalcExpr::Clamp(...))`.
    pub fn clamp(min: Dimension, val: Dimension, max: Dimension) -> Self {
        Self::calc(CalcExpr::Clamp(
            Box::new(CalcExpr::Value(min)),
            Box::new(CalcExpr::Value(val)),
            Box::new(CalcExpr::Value(max)),
        ))
    }
}

impl From<f32> for Dimension {
    fn from(v: f32) -> Self {
        Dimension::Length(v)
    }
}

impl From<f64> for Dimension {
    fn from(v: f64) -> Self {
        Dimension::Length(v as f32)
    }
}

impl From<i32> for Dimension {
    fn from(v: i32) -> Self {
        Dimension::Length(v as f32)
    }
}

impl From<u32> for Dimension {
    fn from(v: u32) -> Self {
        Dimension::Length(v as f32)
    }
}

impl From<i64> for Dimension {
    fn from(v: i64) -> Self {
        Dimension::Length(v as f32)
    }
}

/// Expression tree for CSS `calc(...)`.
#[derive(Clone, Debug, PartialEq)]
pub enum CalcExpr {
    Value(Dimension),
    Add(Box<CalcExpr>, Box<CalcExpr>),
    Sub(Box<CalcExpr>, Box<CalcExpr>),
    Mul(Box<CalcExpr>, f32),
    Div(Box<CalcExpr>, f32),
    Min(Vec<CalcExpr>),
    Max(Vec<CalcExpr>),
    Clamp(Box<CalcExpr>, Box<CalcExpr>, Box<CalcExpr>),
}

/// A dimension that also accepts the `auto` keyword (margin, inset).
#[derive(Clone, Debug, PartialEq)]
pub enum DimensionAuto {
    Auto,
    Value(Dimension),
}

impl Default for DimensionAuto {
    fn default() -> Self {
        Self::Auto
    }
}

impl From<Dimension> for DimensionAuto {
    fn from(d: Dimension) -> Self {
        match d {
            Dimension::Auto => Self::Auto,
            other => Self::Value(other),
        }
    }
}

impl From<f32> for DimensionAuto {
    fn from(v: f32) -> Self {
        Self::Value(Dimension::Length(v))
    }
}

impl From<i32> for DimensionAuto {
    fn from(v: i32) -> Self {
        Self::Value(Dimension::Length(v as f32))
    }
}
