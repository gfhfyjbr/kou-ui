//! Borders, border-radius, outline.

use crate::color::Color;
use crate::dimension::Dimension;

/// Visual style of one of the four sides of a border.
///
/// Both CSS-standard names (`Solid`, `Dashed`, `Dotted`, `Double`,
/// `Groove` / `Ridge` / `Inset` / `Outset`) and the richer set
/// pioneered by Textual (`Round`, `Heavy`, `Ascii`, `Inner`, `Outer`,
/// `Block`, `Thick`, `Hkey`, `Vkey`, `Tall`, `Wide`, `Panel`, `Tab`,
/// `Blank`) are first-class. Renderers translate them to native
/// glyphs; the CSS-only variants for which there's no useful TUI
/// equivalent (`Groove` / `Ridge` / `Inset` / `Outset`) fall back to
/// `Solid` in the TUI.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BorderStyle {
    #[default]
    None,
    Hidden,
    /// Invisible, but still reserves the layout space (CSS-style).
    Blank,
    // ── CSS standard ───────────────────────────────────────────────
    Solid,
    Double,
    Dotted,
    Dashed,
    Groove,
    Ridge,
    Inset,
    Outset,
    // ── TUI-rich (Textual-compatible) ──────────────────────────────
    /// `┌─┐ │ └─┘` but with rounded corners (`╭╮╰╯`).
    Round,
    /// Single-cell heavy lines: `┏━┓ ┃ ┗━┛`.
    Heavy,
    /// `+ - + | + - +` — the most portable, no Unicode required.
    Ascii,
    /// Half-block frame drawn on the parent's background so the rim
    /// reads as living *outside* the widget (`▗▄▖ ▐▌ ▝▀▘`).
    Inner,
    /// Half-block frame drawn on the widget's own background; the
    /// fill bleeds into the rim, the corners face outward
    /// (`▛▀▜ ▌▐ ▙▄▟`).
    Outer,
    /// Heavy block edges, top and bottom inverted (`▄█▀`).
    Block,
    /// Solid full-cell frame (`██▀ █ █▄█`).
    Thick,
    /// Horizontal keylines only — overscores top, underscores bottom.
    Hkey,
    /// Vertical keylines only — thin bars on each side.
    Vkey,
    /// Tall, narrow column-edge frame (`▊▔ ▎▁`).
    Tall,
    /// Wide, low-profile frame mirroring `Tall` (`▎▊ ▁▔`).
    Wide,
    /// Panel-style frame, top reversed against the title slot.
    Panel,
    /// Tab-style frame for top-of-pane affordances.
    Tab,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BorderSide {
    pub width: Dimension,
    pub style: BorderStyle,
    pub color: Color,
}

impl Default for BorderSide {
    fn default() -> Self {
        Self {
            width: Dimension::Length(0.0),
            style: BorderStyle::None,
            color: Color::CurrentColor,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct BorderEdges {
    pub top: BorderSide,
    pub right: BorderSide,
    pub bottom: BorderSide,
    pub left: BorderSide,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BorderRadiusValue {
    Single(Dimension),
    Elliptical(Dimension, Dimension),
}

impl Default for BorderRadiusValue {
    fn default() -> Self {
        Self::Single(Dimension::Length(0.0))
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct BorderRadius {
    pub top_left: BorderRadiusValue,
    pub top_right: BorderRadiusValue,
    pub bottom_right: BorderRadiusValue,
    pub bottom_left: BorderRadiusValue,
}

impl BorderRadius {
    pub fn all(d: Dimension) -> Self {
        let v = BorderRadiusValue::Single(d);
        Self {
            top_left: v.clone(),
            top_right: v.clone(),
            bottom_right: v.clone(),
            bottom_left: v,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub width: Dimension,
    pub style: BorderStyle,
    pub color: Color,
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            width: Dimension::Length(0.0),
            style: BorderStyle::None,
            color: Color::CurrentColor,
        }
    }
}
