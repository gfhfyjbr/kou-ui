//! Typed style subset used by every kou renderer.
//!
//! Renderers translate `Style` to whatever the platform speaks (taffy::Style
//! for layout, terminal colors for TUI, CSS for web). The point is that the
//! user writes one [`Style`] and it just works everywhere.

#![deny(missing_debug_implementations)]

/// A complete style declaration for a single node.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Style {
    // ── Box model ──
    pub width: Option<Dimension>,
    pub height: Option<Dimension>,
    pub min_width: Option<Dimension>,
    pub min_height: Option<Dimension>,
    pub max_width: Option<Dimension>,
    pub max_height: Option<Dimension>,
    pub padding: Edges,
    pub margin: Edges,
    pub border: Edges,

    // ── Layout / Flex ──
    pub display: Display,
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub gap: GapSize,
    /// `flex-grow` — how much of the parent's free main-axis space this
    /// child should claim. `None` keeps the taffy default (`0`, no growth).
    pub flex_grow: Option<f32>,
    /// `flex-shrink` — how aggressively this child gives up its size when
    /// the parent runs out of room. `None` keeps the taffy/CSS default
    /// (`1`).
    pub flex_shrink: Option<f32>,
    /// `flex-basis` — the child's hypothetical main-axis size before
    /// grow/shrink kicks in. `None` ≡ `auto`.
    pub flex_basis: Option<Dimension>,

    // ── Visual ──
    pub background: Option<Color>,
    pub color: Option<Color>,
    pub border_color: Option<Color>,
    pub border_radius: Option<f32>,

    // ── Text ──
    pub font_size: Option<f32>,
    pub font_weight: FontWeight,

    // ── Position ──
    pub position: Position,
    pub inset: Edges,

    /// Whether descendants that fall outside this box should be rendered
    /// (`Visible`, default) or clipped (`Hidden`).
    ///
    /// Layout-wise the box still occupies its computed size — `Hidden`
    /// only affects painting: the TUI / Web renderer drops cells outside
    /// the box.
    pub overflow: Overflow,

    /// Horizontal scroll offset in logical pixels. The renderer shifts
    /// every descendant of this box left by `scroll_x`. Layout itself
    /// is unaffected — this is a paint-time translation only and must be
    /// paired with `overflow = Hidden` to do anything useful.
    pub scroll_x: f32,
    /// Vertical scroll offset (see [`Style::scroll_x`]).
    pub scroll_y: f32,
}

impl Style {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn flex_row() -> Self {
        Self {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            ..Self::default()
        }
    }

    pub fn flex_col() -> Self {
        Self {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Self::default()
        }
    }

    pub fn width(mut self, w: impl Into<Dimension>) -> Self {
        self.width = Some(w.into());
        self
    }

    pub fn height(mut self, h: impl Into<Dimension>) -> Self {
        self.height = Some(h.into());
        self
    }

    pub fn min_width(mut self, value: impl Into<Dimension>) -> Self {
        self.min_width = Some(value.into());
        self
    }

    pub fn min_height(mut self, value: impl Into<Dimension>) -> Self {
        self.min_height = Some(value.into());
        self
    }

    pub fn max_width(mut self, value: impl Into<Dimension>) -> Self {
        self.max_width = Some(value.into());
        self
    }

    pub fn max_height(mut self, value: impl Into<Dimension>) -> Self {
        self.max_height = Some(value.into());
        self
    }

    pub fn padding(mut self, p: f32) -> Self {
        self.padding = Edges::all(p);
        self
    }

    /// Set left/right padding only, preserving the current vertical
    /// padding. Useful for buttons where you want wide horizontal
    /// breathing room without growing the row taller.
    pub fn padding_x(mut self, value: f32) -> Self {
        self.padding.left = value;
        self.padding.right = value;
        self
    }

    /// Set top/bottom padding only, preserving the current horizontal
    /// padding.
    pub fn padding_y(mut self, value: f32) -> Self {
        self.padding.top = value;
        self.padding.bottom = value;
        self
    }

    pub fn margin(mut self, m: f32) -> Self {
        self.margin = Edges::all(m);
        self
    }

    pub fn gap(mut self, g: f32) -> Self {
        self.gap = GapSize::all(g);
        self
    }

    pub fn background(mut self, c: Color) -> Self {
        self.background = Some(c);
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }

    /// Glyph height in logical pixels.
    ///
    /// Renderer semantics:
    /// * `None` or `<= 1.0` — native single-line text (the default).
    /// * `> 1.0` — rendered as a bitmap glyph. The TUI renderer rounds the
    ///   request to the nearest multiple of the bundled 8×8 font (8 → ×1,
    ///   16 → ×2, 24 → ×3, ...).
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = weight;
        self
    }

    pub fn justify_content(mut self, j: JustifyContent) -> Self {
        self.justify_content = j;
        self
    }

    pub fn align_items(mut self, a: AlignItems) -> Self {
        self.align_items = a;
        self
    }

    pub fn flex_direction(mut self, d: FlexDirection) -> Self {
        self.flex_direction = d;
        self
    }

    pub fn flex_grow(mut self, value: f32) -> Self {
        self.flex_grow = Some(value);
        self
    }

    pub fn flex_shrink(mut self, value: f32) -> Self {
        self.flex_shrink = Some(value);
        self
    }

    pub fn flex_basis(mut self, value: impl Into<Dimension>) -> Self {
        self.flex_basis = Some(value.into());
        self
    }

    pub fn overflow(mut self, value: Overflow) -> Self {
        self.overflow = value;
        self
    }

    pub fn scroll_x(mut self, value: f32) -> Self {
        self.scroll_x = value;
        self
    }

    pub fn scroll_y(mut self, value: f32) -> Self {
        self.scroll_y = value;
        self
    }
}

/// What to do with content that overflows a box.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Overflow {
    /// Render every descendant, regardless of whether it leaves the box.
    #[default]
    Visible,
    /// Clip descendants at the box boundary.
    Hidden,
    /// Clip descendants AND let the renderer scroll them in response to
    /// wheel / trackpad events. The container becomes a scroll viewport
    /// without the application having to maintain its own
    /// `use_state` + `on_scroll` plumbing.
    Scroll,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum Dimension {
    /// Length in logical pixels (TUI: rounded to cells).
    Length(f32),
    /// Percentage of parent (`0.0..=100.0`).
    Percent(f32),
    /// Let the layout engine decide.
    #[default]
    Auto,
}

impl From<f32> for Dimension {
    fn from(v: f32) -> Self {
        Dimension::Length(v)
    }
}

impl From<i32> for Dimension {
    fn from(v: i32) -> Self {
        Dimension::Length(v as f32)
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Edges {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    pub fn all(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    pub fn horizontal(h: f32) -> Self {
        Self {
            left: h,
            right: h,
            ..Self::default()
        }
    }

    pub fn vertical(v: f32) -> Self {
        Self {
            top: v,
            bottom: v,
            ..Self::default()
        }
    }
}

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

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum Display {
    #[default]
    Block,
    Flex,
    Grid,
    None,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum JustifyContent {
    #[default]
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum AlignItems {
    #[default]
    FlexStart,
    FlexEnd,
    Stretch,
    Center,
    Baseline,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum Position {
    #[default]
    Relative,
    Absolute,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum FontWeight {
    Thin,
    Light,
    #[default]
    Normal,
    Bold,
    Black,
}

/// 8-bit-per-channel RGBA color.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const RED: Self = Self::rgb(255, 0, 0);
    pub const GREEN: Self = Self::rgb(0, 255, 0);
    pub const BLUE: Self = Self::rgb(0, 0, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}
