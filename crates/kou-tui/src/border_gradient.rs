//! Gradient border attachment — recolour a node's border ring with a
//! cyclic multi-stop gradient, sampled **per cell** along the perimeter.
//!
//! The regular border pipeline paints one colour per side; this attachment
//! runs as a post-pass over the freshly drawn rim and rewrites every ring
//! cell's foreground with a colour interpolated between the gradient's
//! stops, so a 6-stop rainbow really *travels around* the frame instead of
//! flipping four solid edges. Animate it by attaching a new gradient with a
//! advanced [`phase`](BorderGradient::phase) each render (the reconciler
//! diffs the attachment by `Rc::ptr_eq`, same as [`Pixmap`](crate::Pixmap)
//! — one `SetAttribute` mutation per frame).
//!
//! ```ignore
//! div()
//!     .style(Style::new().border(1.0).border_style(BorderStyle::Round))
//!     .attr(
//!         AttrName::Custom(BORDER_GRADIENT_ATTR_NAME),
//!         BorderGradient { stops, phase }.attach(),
//!     )
//! ```

use std::rc::Rc;

use kou_renderer::AttrValue;
use kou_style::Color;

/// Attribute name under which a [`BorderGradient`] is attached to a node.
pub const BORDER_GRADIENT_ATTR_NAME: &str = "kou-tui-border-gradient";

/// A cyclic colour gradient laid out along a border's perimeter.
#[derive(Debug, Clone)]
pub struct BorderGradient {
    /// Colour stops, distributed evenly around the loop. Two or more give
    /// a smooth interpolated cycle; a single stop paints a solid rim.
    pub stops: Vec<Color>,
    /// Offset in *turns* (`1.0` = one full lap around the perimeter).
    /// Increment every frame for a crawling animation.
    pub phase: f32,
}

impl BorderGradient {
    /// Colour at position `t` (in turns) around the loop, phase applied.
    pub fn sample(&self, t: f32) -> Color {
        match self.stops.len() {
            0 => Color::WHITE,
            1 => self.stops[0],
            n => {
                let pos = (t + self.phase).rem_euclid(1.0) * n as f32;
                let from = (pos.floor() as usize) % n;
                let to = (from + 1) % n;
                lerp_srgb(self.stops[from], self.stops[to], pos.fract())
            }
        }
    }

    /// Box this gradient into an [`AttrValue::Any`], ready for
    /// [`ElementBuilder::attr`](kou_core::ElementBuilder::attr).
    pub fn attach(self) -> AttrValue {
        AttrValue::Any(Rc::new(self))
    }
}

/// Channel-wise linear blend in sRGB — visually fine for a 1-cell rim.
fn lerp_srgb(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let [ar, ag, ab, _] = a.to_srgb_u8();
    let [br, bg, bb, _] = b.to_srgb_u8();
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color::rgb(mix(ar, br), mix(ag, bg), mix(ab, bb))
}
