//! Error type for shader compilation and GPU access.

/// Everything that can go wrong between "here is a GLSL string" and
/// "here is an RGBA frame".
///
/// `Clone` so the process-wide GPU context can cache an initialisation
/// failure and hand it to every subsequent caller.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ShaderError {
    /// No GPU adapter available (headless CI without lavapipe, missing
    /// drivers, …).
    #[error("no compatible GPU adapter: {0}")]
    NoAdapter(String),

    /// The adapter refused to give us a device.
    #[error("GPU device request failed: {0}")]
    Device(String),

    /// naga rejected the GLSL — carries the full diagnostic, including
    /// line/column inside the *wrapped* source for Shadertoy-dialect
    /// shaders.
    #[error("GLSL shader failed to compile:\n{0}")]
    Compile(String),

    /// Mapping the readback buffer failed mid-playback.
    #[error("GPU readback failed: {0}")]
    Readback(String),
}
