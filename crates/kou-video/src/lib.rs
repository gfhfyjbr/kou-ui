//! # kou-video
//!
//! ASCII-video component for the `kou-ui` framework.
//!
//! Plays animated frames in a terminal through four render modes:
//! crisp coloured **half-blocks**, high-resolution **braille** dots,
//! classic monochrome **ASCII**, or **coloured ASCII** that blends
//! shape and palette. Sources are pluggable through the
//! [`VideoSource`] trait; bundled adapters cover animated GIFs
//! (default), FFmpeg-decoded files (opt-in via the `ffmpeg` feature)
//! and GPU-rendered GLSL shaders (the `kou-shader` crate).
//!
//! ## Quick start
//!
//! (`ignore`d as a doctest: the example launches through the `kou-ui`
//! facade, which depends on this crate — linking it back here would be
//! circular.)
//!
//! ```ignore
//! use kou_ui::prelude::*;
//! use kou_video::{ascii_video, use_video, GifSource, RenderMode};
//!
//! fn app() -> Element {
//!     let video = use_video(|| GifSource::open("demo.gif").unwrap());
//!     ascii_video(video)
//!         .mode(RenderMode::HalfBlock)
//!         .cols(80)
//!         .rows(30)
//!         .fps(15.0)
//!         .looping(true)
//!         .build()
//! }
//!
//! fn main() {
//!     kou_ui::tui::launch(app).unwrap();
//! }
//! ```
//!
//! ## Render modes
//!
//! | Mode                       | Cells | Colour     | Notes                                              |
//! |----------------------------|-------|------------|----------------------------------------------------|
//! | [`RenderMode::HalfBlock`]  | 1 ↔ 2 pixels | fg + bg per cell | Highest colour resolution. Default.              |
//! | [`RenderMode::Braille`]    | 1 ↔ 2×4 dots | fg per cell      | Highest spatial resolution; luma-driven dots.     |
//! | [`RenderMode::AsciiGradient`] | 1 ↔ 1 pixel | monochrome      | Lightest renderer load. Retro look.              |
//! | [`RenderMode::ColoredAscii`]  | 1 ↔ 1 pixel | fg per cell      | Full-colour ASCII art.                            |
//!
//! ## Adding your own sources
//!
//! Implement [`VideoSource`] for anything that can yield [`Frame`]s
//! (camera, RTSP stream, procedural noise, …) and pass it to
//! [`use_video`]:
//!
//! ```no_run
//! use kou_video::{Frame, VideoSource};
//!
//! struct Counter { i: u32 }
//! impl VideoSource for Counter {
//!     fn dimensions(&self) -> (u32, u32) { (64, 64) }
//!     fn next_frame(&mut self) -> Option<Frame> {
//!         self.i = self.i.wrapping_add(1);
//!         Some(Frame::blank(64, 64))
//!     }
//!     fn reset(&mut self) { self.i = 0; }
//! }
//! ```

#![deny(missing_debug_implementations)]

mod component;
pub mod frame;
mod render;
mod source;

#[cfg(feature = "gif")]
mod gif_source;

#[cfg(feature = "ffmpeg")]
mod ffmpeg_source;

#[cfg(any(feature = "gif", feature = "ffmpeg"))]
mod auto_source;

pub use crate::component::{AsciiVideoBuilder, Fps, VideoConfig, ascii_video, use_video};
pub use crate::frame::Frame;
pub use crate::render::{DEFAULT_ASCII_RAMP, RenderMode};
pub use crate::source::{VideoHandle, VideoSource, video_handle};

#[cfg(feature = "gif")]
pub use crate::gif_source::{GifLoadError, GifSource};

#[cfg(feature = "ffmpeg")]
pub use crate::ffmpeg_source::{FfmpegError, FfmpegSource};

#[cfg(any(feature = "gif", feature = "ffmpeg"))]
pub use crate::auto_source::{MediaKind, OpenError, detect_kind, open};
