//! End-to-end smoke tests: compile a shader, pull a frame, check pixels.
//!
//! Both tests skip silently when no GPU adapter is available (bare CI
//! containers) — everything else about the crate is still exercised by
//! the workspace build.

use kou_shader::{GlslSource, ShaderError};
use kou_video::VideoSource;

/// UV-gradient test card: red ramps left→right, green bottom→top
/// (Shadertoy's bottom-left origin).
const GRADIENT: &str = r#"
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    fragColor = vec4(uv.x, uv.y, 0.25, 1.0);
}
"#;

#[test]
fn renders_a_shadertoy_frame() {
    let mut source = match GlslSource::new(GRADIENT, 64, 32) {
        Ok(source) => source,
        Err(ShaderError::NoAdapter(_) | ShaderError::Device(_)) => return,
        Err(err) => panic!("unexpected setup failure: {err}"),
    };

    let frame = source.next_frame().expect("first frame");
    assert_eq!((frame.width, frame.height), (64, 32));
    assert_eq!(frame.rgba.len(), 64 * 32 * 4);
    assert!(
        frame.rgba.chunks_exact(4).all(|px| px[3] == 255),
        "wrapper must force alpha to 1.0"
    );

    let pixel = |x: u32, y: u32| -> [u8; 3] {
        let i = ((y * frame.width + x) * 4) as usize;
        [frame.rgba[i], frame.rgba[i + 1], frame.rgba[i + 2]]
    };
    // Buffer row 0 is the visual top. With Shadertoy's bottom-left
    // origin that's uv.y ≈ 1 (green high); the bottom row is uv.y ≈ 0.
    assert!(pixel(0, 0)[1] > 200, "top-left: {:?}", pixel(0, 0));
    assert!(pixel(0, 31)[1] < 60, "bottom-left: {:?}", pixel(0, 31));
    assert!(pixel(63, 0)[0] > 200, "top-right: {:?}", pixel(63, 0));
    assert!(pixel(0, 0)[0] < 60, "top-left red: {:?}", pixel(0, 0));

    // `reset` rewinds the clock and the frame counter without touching
    // the GPU state — the next pull must still work.
    source.reset();
    assert!(source.next_frame().is_some());
}

#[test]
fn glsl_errors_surface_as_compile_diagnostics() {
    let result = GlslSource::new(
        "void mainImage(out vec4 c, in vec2 p) { c = banana; }",
        8,
        8,
    );
    match result {
        Err(ShaderError::Compile(message)) => {
            assert!(!message.is_empty(), "diagnostic must not be empty");
        }
        Err(ShaderError::NoAdapter(_) | ShaderError::Device(_)) => (),
        Ok(_) => panic!("nonsense GLSL must not compile"),
        Err(err) => panic!("expected a compile error, got: {err}"),
    }
}
