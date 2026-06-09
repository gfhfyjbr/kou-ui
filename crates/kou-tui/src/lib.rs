//! TUI renderer for kou-ui.
//!
//! Owns the terminal, a `taffy` layout tree mirroring the host tree, and
//! synthesizes [`DomEvent`]s from `crossterm` input.
//!
//! Large text (`Style::font_size > 1`) is rendered via the bundled 5×7
//! bitmap font ([`font`]) and packed two pixels per terminal row using
//! Unicode half-block characters — that gives roughly square "pixels"
//! despite the 1:2 cell aspect ratio of typical terminals.

#![deny(missing_debug_implementations)]

pub mod border_gradient;
pub mod font;
pub mod pixmap;
mod renderer;
mod scheduler;

pub use border_gradient::{BORDER_GRADIENT_ATTR_NAME, BorderGradient};
pub use pixmap::{PIXMAP_ATTR_NAME, Pixmap, PixmapMode};
pub use renderer::{LaunchError, LaunchOptions, TuiRenderer, launch, launch_with_options};
pub use scheduler::TuiHostRuntime;

pub use kou_renderer::HostId;

/// Current size of the controlling terminal (`(cols, rows)`).
///
/// Falls back to `(80, 24)` when the underlying syscall fails — the same
/// default the renderer uses, so callers always see consistent numbers.
pub fn terminal_size() -> (u16, u16) {
    crossterm::terminal::size().unwrap_or((80, 24))
}
