//! GLSL fragment shaders rendered into the terminal.
//!
//! `kou-shader` compiles a Shadertoy-style (or raw Vulkan-flavoured) GLSL
//! fragment shader with `wgpu`, renders it offscreen at a configurable
//! resolution, reads the pixels back and hands them to the existing
//! `kou-video` → `kou-tui` pixmap pipeline. A shader is just another
//! [`VideoSource`](kou_video::VideoSource): every component feature of the
//! video player — half-block / braille / ASCII modes, `fit_terminal`,
//! colour quantisation, play/pause — works on shaders unchanged.
//!
//! ```ignore
//! use kou_shader::use_glsl;
//! use kou_video::{ascii_video, RenderMode};
//!
//! const PLASMA: &str = r#"
//! void mainImage(out vec4 fragColor, in vec2 fragCoord) {
//!     vec2 uv = fragCoord / iResolution.xy;
//!     vec3 col = 0.5 + 0.5 * cos(iTime + uv.xyx + vec3(0.0, 2.0, 4.0));
//!     fragColor = vec4(col, 1.0);
//! }
//! "#;
//!
//! fn app() -> kou_core::Element {
//!     let shader = use_glsl(PLASMA, 256, 144);
//!     ascii_video(shader)
//!         .mode(RenderMode::HalfBlock)
//!         .fit_terminal(0.9)
//!         .fps(30.0)
//!         .build()
//! }
//! ```
//!
//! ## Shader dialects
//!
//! * **Shadertoy** — the source defines
//!   `void mainImage(out vec4 fragColor, in vec2 fragCoord)`. The crate
//!   wraps it with a `#version 450` prelude, the uniform block below and a
//!   `main()` that flips `gl_FragCoord` to Shadertoy's bottom-left origin.
//!   Output alpha is forced to 1.0 (Shadertoy convention — and a
//!   transparent pixel would punch a hole in the terminal pixmap).
//! * **Raw** — the source defines `void main()` itself. It is compiled
//!   verbatim as Vulkan-flavoured GLSL (`#version 450`, explicit
//!   `layout(location = 0) out vec4`, optional
//!   `layout(set = 0, binding = 0)` uniform block matching
//!   [`SHADERTOY_UNIFORMS_GLSL`]).
//!
//! Available uniforms (Shadertoy names): `iResolution` (vec3), `iTime`
//! (seconds), `iTimeDelta`, `iFrame`, `iFrameRate` and `iMouse` (drive it
//! from terminal mouse events via [`GlslSource::mouse_handle`]).
//! Texture channels (`iChannelN`) are not supported.

#![deny(missing_debug_implementations)]

mod error;
mod gpu;
mod source;

pub use crate::error::ShaderError;
pub use crate::source::{GlslSource, MouseHandle, SHADERTOY_UNIFORMS_GLSL};

/// Compile `source` once per component and return it as a
/// [`VideoHandle`](kou_video::VideoHandle) ready for
/// [`ascii_video`](kou_video::ascii_video).
///
/// `width` × `height` is the offscreen render resolution in pixels — the
/// pixmap rasteriser downsamples it to the terminal grid, so pick roughly
/// 2–4× the target cell count per axis (e.g. 256×144 for a near-fullscreen
/// player).
///
/// Panics on shader compile errors with the full naga diagnostic; use
/// [`GlslSource::new`] + [`kou_video::use_video`] when you'd rather handle
/// the error yourself.
pub fn use_glsl(source: &'static str, width: u32, height: u32) -> kou_video::VideoHandle {
    kou_video::use_video(|| {
        GlslSource::new(source, width, height)
            .unwrap_or_else(|err| panic!("kou-shader: {err}"))
    })
}
