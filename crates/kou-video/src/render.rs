//! Build a single host element carrying the latest frame as a
//! [`kou_tui::Pixmap`] attachment.
//!
//! Why one element instead of one-per-cell:
//!
//! For a typical 96×32 cell player a per-cell tree would be 3000+
//! `<span>`s (or worse, run-length-compressed runs that for high-detail
//! frames degrade to ~1 span per cell anyway). Every frame the
//! reconciler would diff thousands of attribute pairs, even though the
//! visible output is "just colour those cells differently".
//!
//! With the pixmap attachment the reconciler diffs **one**
//! `SetAttribute` mutation per frame (`Rc::ptr_eq` on the boxed
//! pixmap), and the TUI renderer rasterises the bitmap into terminal
//! cells in a single nearest-neighbour pass. Half-block / coloured-
//! ASCII / monochrome ASCII all share the same code path on the
//! renderer side, so all three modes run at the same speed.

use kou_core::{Element, div};
use kou_renderer::AttrName;
use kou_style::Style;
use kou_tui::pixmap::{PIXMAP_ATTR_NAME, Pixmap, PixmapMode};

use crate::frame::Frame;

/// Mode selector mirrored at the kou-video surface so callers don't
/// have to import [`kou_tui::pixmap::PixmapMode`] directly.
///
/// Variants map 1:1 to [`PixmapMode`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    HalfBlock,
    AsciiGradient,
    ColoredAscii,
    /// 2×4 braille dots per cell (`U+2800` block) — highest spatial
    /// resolution of the four modes, one foreground colour per cell.
    /// Best for line art and luma-dominated content.
    Braille,
}

impl Default for RenderMode {
    fn default() -> Self {
        Self::HalfBlock
    }
}

impl RenderMode {
    fn to_pixmap_mode(self) -> PixmapMode {
        match self {
            Self::HalfBlock => PixmapMode::HalfBlock,
            Self::AsciiGradient => PixmapMode::AsciiGradient,
            Self::ColoredAscii => PixmapMode::ColoredAscii,
            Self::Braille => PixmapMode::Braille,
        }
    }
}

/// Default intensity ramp for the ASCII modes — short, prints crisp.
pub const DEFAULT_ASCII_RAMP: &str = " .:-=+*#%@";

/// Build the player element for one frame.
///
/// `cols` and `rows` are **terminal cells**. The renderer downsamples
/// the source bitmap into that grid (nearest-neighbour, ~free) when it
/// paints. Setting `width(cols)` / `height(rows)` on the wrapper div
/// reserves the exact box for taffy so neighbouring widgets reflow
/// predictably regardless of mode.
///
/// `quantize_bits` controls colour quantisation (1..=8, default 8 =
/// true colour). Lower values collapse neighbouring colours so the
/// renderer emits fewer `SetColor` escapes per frame — see
/// [`kou_tui::pixmap::Pixmap`] for the trade-offs.
pub(crate) fn render_frame(
    frame: &Frame,
    cols: u32,
    rows: u32,
    mode: RenderMode,
    ramp: &'static str,
    quantize_bits: u8,
) -> Element {
    if cols == 0 || rows == 0 {
        return div().build();
    }

    let pixmap = Pixmap {
        width: frame.width,
        height: frame.height,
        rgba: frame.rgba.clone(),
        mode: mode.to_pixmap_mode(),
        ascii_ramp: ramp,
        quantize_bits,
    };

    div()
        .style(Style::new().width(cols as f32).height(rows as f32))
        .attr(AttrName::Custom(PIXMAP_ATTR_NAME), pixmap.attach())
        .build()
}
