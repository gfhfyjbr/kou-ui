//! Pixmap attachment — pin an off-tree RGBA bitmap to a host node and
//! let the TUI renderer paint it in one shot via direct cell writes.
//!
//! Without this, painting a video frame would require thousands of
//! `<span>` elements per frame (one per coloured run) and the
//! reconciler diff would dominate the frame budget. With it, every
//! frame is one element + one `SetAttribute` mutation:
//!
//! 1. The component builds a [`Pixmap`] from the latest decoded frame
//!    and wraps it in an [`AttrValue::Any`] via [`Pixmap::attach`].
//! 2. The reconciler diffs the attribute by `Rc::ptr_eq`; new pixmap
//!    handle ⇒ one `SetAttribute` mutation.
//! 3. On paint, [`TuiRenderer`](crate::TuiRenderer) sees the
//!    attribute on the host node, downcasts the `Rc<dyn ErasedValue>`
//!    back to a `&Pixmap`, and writes every cell of the node's layout
//!    rect directly into the terminal buffer.
//!
//! The actual cell-level drawing lives in `renderer.rs` so it can
//! reach the private `TermBuffer`; this module is purely the public
//! handle.

use std::rc::Rc;

use kou_renderer::AttrValue;

/// Attribute name under which a [`Pixmap`] is attached to a host node.
///
/// Set on the node via
/// `.attr(AttrName::Custom(PIXMAP_ATTR_NAME), pixmap.attach())`.
pub const PIXMAP_ATTR_NAME: &str = "kou-tui-pixmap";

/// How a [`Pixmap`] should be rasterised into terminal cells.
///
/// Semantics match the three modes in `kou-video`:
///
/// * [`HalfBlock`](Self::HalfBlock) — each terminal row carries two
///   pixel rows via `▀` (`U+2580`). Foreground = top pixel,
///   background = bottom pixel. Highest fidelity.
/// * [`AsciiGradient`](Self::AsciiGradient) — pick a glyph from
///   [`Pixmap::ascii_ramp`] by Rec.601 luma. Monochrome, lightest
///   path through the renderer.
/// * [`ColoredAscii`](Self::ColoredAscii) — glyph from the ramp as in
///   `AsciiGradient`, with the average pixel colour painted as the
///   cell's foreground.
/// * [`Braille`](Self::Braille) — each cell is a 2×4 dot matrix from the
///   Unicode braille block (`U+2800`–`U+28FF`): 8 luma samples per cell,
///   the highest spatial resolution of the four modes, but only one
///   foreground colour per cell. Best for line art, plotted data and
///   shader/noise content where shape matters more than colour fidelity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixmapMode {
    HalfBlock,
    AsciiGradient,
    ColoredAscii,
    Braille,
}

/// A row-major RGBA bitmap plus the rasterisation policy and ramp
/// the renderer should use.
///
/// `rgba.len()` must equal `width * height * 4`. Construct one
/// [`Pixmap`] per video frame, hand it to a host node via
/// [`attach`](Self::attach), and let the renderer do the rest.
///
/// ### `quantize_bits`
///
/// The bottleneck for [`PixmapMode::HalfBlock`] on a high-detail
/// frame isn't our painter — it's `stdout`. Every cell whose
/// foreground or background differs from the previous one forces a
/// fresh `SetForegroundColor` / `SetBackgroundColor` escape (~15
/// bytes each); a true-colour 96×32 frame is then ~90 KB of escape
/// traffic per frame, which terminals like iTerm2 / kitty start to
/// struggle with above 30 fps.
///
/// `quantize_bits` is the number of **most-significant bits per RGB
/// channel** that survive rasterisation. Lower values collapse
/// neighbouring colours together — the per-cell ANSI cache in the
/// renderer then deduplicates them, dropping the escape count by a
/// large factor on smooth gradients without a visible quality hit.
///
/// | Bits | Palette                | Notes                                                  |
/// |------|------------------------|--------------------------------------------------------|
/// | 8    | 16 777 216             | True colour, no quantisation, slowest on detailed frames |
/// | 6    | 262 144                | Imperceptible on most content, ~2× fewer escapes       |
/// | 5    | 32 768                 | Subtle banding on slow gradients, ~4× faster           |
/// | 4    | 4 096                  | Obvious banding, fastest                                |
///
/// Defaults to `8` (true colour). Set explicitly when the source is
/// a smooth-gradient signal (plasma, fluid sim, gameplay HUDs) and
/// you want parity with the ASCII modes.
#[derive(Debug, Clone)]
pub struct Pixmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub mode: PixmapMode,
    pub ascii_ramp: &'static str,
    pub quantize_bits: u8,
}

impl Pixmap {
    /// Sample one pixel. Returns black-transparent when out of bounds —
    /// the renderer downsamples near the edges and shouldn't have to
    /// special-case the corners. The same fallback covers an `rgba`
    /// buffer shorter than `width * height * 4`: every field is `pub`,
    /// so a malformed pixmap must degrade gracefully instead of
    /// panicking deep inside paint.
    #[inline]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.width || y >= self.height {
            return [0, 0, 0, 0];
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        match self.rgba.get(i..i + 4) {
            Some(px) => [px[0], px[1], px[2], px[3]],
            None => [0, 0, 0, 0],
        }
    }

    /// Quantisation mask derived from [`quantize_bits`](Self::quantize_bits).
    /// `0xFF` ⇒ no quantisation (true colour); `0xF0` ⇒ 4 bits per channel.
    #[inline]
    pub fn quantize_mask(&self) -> u8 {
        let bits = self.quantize_bits.clamp(1, 8);
        if bits == 8 {
            0xFF
        } else {
            !((1u8 << (8 - bits)) - 1)
        }
    }

    /// Box this pixmap into an [`AttrValue::Any`], ready to be hung on
    /// a host node via [`ElementBuilder::attr`](kou_core::ElementBuilder::attr).
    pub fn attach(self) -> AttrValue {
        AttrValue::Any(Rc::new(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_tolerates_short_rgba_buffer() {
        // All fields are `pub`, so a buffer shorter than
        // `width * height * 4` must read as transparent instead of
        // panicking mid-paint.
        let pix = Pixmap {
            width: 2,
            height: 2,
            rgba: vec![1, 2, 3, 4], // 1 of the 4 advertised pixels
            mode: PixmapMode::HalfBlock,
            ascii_ramp: " .:#",
            quantize_bits: 8,
        };
        assert_eq!(pix.pixel(0, 0), [1, 2, 3, 4]);
        assert_eq!(pix.pixel(1, 1), [0, 0, 0, 0]); // short read
        assert_eq!(pix.pixel(5, 0), [0, 0, 0, 0]); // out of bounds
    }
}
