//! `shader` example — GLSL fragment shaders rendered live in the terminal.
//!
//! Three Shadertoy-style shaders are compiled on the GPU via `kou-shader`,
//! rendered offscreen at 384×216 and rasterised into terminal cells by the
//! regular `kou-video` player:
//!
//! ```bash
//! cargo run -p shader --release
//! ```
//!
//! Controls (mouse-click the buttons):
//!
//! * **PLASMA / TUNNEL / WAVES** — switch shader.
//! * **HALF / BRAILLE / ASCII / COLOR** — switch rasterisation mode.
//! * **PAUSE / PLAY** — freeze / resume `iTime`.
//! * **Esc / Ctrl-C** — quit.
//!
//! The footer clock is driven by the new `use_interval` hook — one host
//! wake-up per second, no frame-rate polling.

use kou_shader::use_glsl;
use kou_ui::prelude::*;
use kou_ui::style::{AlignItems, Dimension, JustifyContent};
use kou_video::{RenderMode, VideoHandle, ascii_video};

/// Offscreen render resolution. The pixmap rasteriser averages it down to
/// the terminal grid, so ~2× the typical cell count per axis is plenty.
const SHADER_W: u32 = 384;
const SHADER_H: u32 = 216;

/// Fraction of the terminal the picture occupies.
const TERMINAL_FILL: f32 = 0.88;

// ── Shaders (Shadertoy dialect: `mainImage`, `iTime`, `iResolution`) ──────

const PLASMA: &str = r#"
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord * 2.0 - iResolution.xy) / iResolution.y;
    float t = iTime * 0.6;
    float v = sin(uv.x * 3.0 + t)
            + sin(uv.y * 4.0 - t * 1.3)
            + sin((uv.x + uv.y) * 2.5 + t * 0.7)
            + sin(length(uv) * 5.0 - t * 1.1);
    vec3 col = 0.5 + 0.5 * cos(6.2831853 * (v * 0.25 + vec3(0.0, 0.33, 0.67)) + t);
    fragColor = vec4(col, 1.0);
}
"#;

const TUNNEL: &str = r#"
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 p = (fragCoord * 2.0 - iResolution.xy) / iResolution.y;
    float r = max(length(p), 1e-3);
    float a = atan(p.y, p.x);
    vec2 uv = vec2(0.35 / r + iTime * 0.8, a * 3.0 / 3.1415926);
    float checker = mod(floor(uv.x * 4.0) + floor(uv.y * 4.0), 2.0);
    vec3 wall = mix(vec3(0.95, 0.55, 0.15), vec3(0.15, 0.35, 0.85), checker);
    // Depth fade towards the centre of the tunnel.
    fragColor = vec4(wall * smoothstep(0.0, 0.7, r), 1.0);
}
"#;

const WAVES: &str = r#"
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec3 col = vec3(0.0);
    for (int i = 0; i < 5; i++) {
        float fi = float(i);
        float y = 0.5 + 0.2 * sin(uv.x * (3.0 + fi * 1.7) + iTime * (0.6 + fi * 0.23) + fi * 1.7);
        float d = abs(uv.y - y);
        vec3 tint = 0.5 + 0.5 * cos(6.2831853 * (fi / 5.0 + vec3(0.0, 0.33, 0.67)));
        col += (0.014 / max(d, 0.002)) * tint;
    }
    col = 1.0 - exp(-col);
    fragColor = vec4(col, 1.0);
}
"#;

const SHADER_NAMES: [&str; 3] = ["PLASMA", "TUNNEL", "WAVES"];

// ── UI ─────────────────────────────────────────────────────────────────────

type ClickHandler = Box<dyn Fn(&DomEvent<kou_ui::renderer::HostId>)>;

fn pill(label: String, bg: Color, on_click: ClickHandler) -> Element {
    button()
        .style(
            Style::flex_row()
                .padding_x(2.0)
                .padding_y(1.0)
                .background(bg)
                .color(Color::WHITE)
                .justify_content(JustifyContent::Center)
                .align_items(AlignItems::Center),
        )
        .on(EventKind::Click, std::rc::Rc::from(on_click))
        .child(text(label))
        .build()
}

#[allow(clippy::too_many_arguments)]
fn toolbar(
    shader_idx: usize,
    set_shader: Setter<usize>,
    mode: RenderMode,
    set_mode: Setter<RenderMode>,
    playing: bool,
    set_playing: Setter<bool>,
) -> Element {
    let shader_btn = |idx: usize| -> Element {
        let bg = if idx == shader_idx {
            Color::rgb(150, 90, 200)
        } else {
            Color::rgb(55, 40, 75)
        };
        let setter = set_shader.clone();
        pill(
            SHADER_NAMES[idx].to_string(),
            bg,
            Box::new(move |_| setter.set(idx)),
        )
    };

    let mode_btn = |label: &str, m: RenderMode| -> Element {
        let bg = if m == mode {
            Color::rgb(80, 140, 200)
        } else {
            Color::rgb(40, 60, 80)
        };
        let setter = set_mode.clone();
        pill(label.to_string(), bg, Box::new(move |_| setter.set(m)))
    };

    let play_btn = {
        let label = if playing { "PAUSE" } else { "PLAY" };
        let bg = if playing {
            Color::rgb(180, 80, 80)
        } else {
            Color::rgb(60, 140, 80)
        };
        let setter = set_playing.clone();
        pill(
            label.to_string(),
            bg,
            Box::new(move |_| setter.update(|p| *p = !*p)),
        )
    };

    div()
        .style(
            Style::flex_row()
                .gap(2.0)
                .padding(1.0)
                .align_items(AlignItems::Center),
        )
        .child(shader_btn(0))
        .child(shader_btn(1))
        .child(shader_btn(2))
        .child(div().style(Style::new().width(2.0)).build())
        .child(mode_btn("HALF", RenderMode::HalfBlock))
        .child(mode_btn("BRAILLE", RenderMode::Braille))
        .child(mode_btn("ASCII", RenderMode::AsciiGradient))
        .child(mode_btn("COLOR", RenderMode::ColoredAscii))
        .child(div().style(Style::new().width(2.0)).build())
        .child(play_btn)
        .build()
}

fn app() -> Element {
    let (shader_idx, set_shader) = use_state(|| 0usize);
    let (mode, set_mode) = use_state(|| RenderMode::HalfBlock);
    let (playing, set_playing) = use_state(|| true);

    // One compiled pipeline per shader, all sharing the process-wide GPU
    // device. Hooks must run unconditionally, so all three compile up
    // front (~ms each) and the toolbar just picks a handle.
    let plasma = use_glsl(PLASMA, SHADER_W, SHADER_H);
    let tunnel = use_glsl(TUNNEL, SHADER_W, SHADER_H);
    let waves = use_glsl(WAVES, SHADER_W, SHADER_H);
    let source: VideoHandle = match *shader_idx {
        1 => tunnel,
        2 => waves,
        _ => plasma,
    };

    // Footer uptime — one timer wake-up per second via `use_interval`.
    let (uptime, set_uptime) = use_state(|| 0u32);
    use_interval(1000, move || set_uptime.update(|s| *s += 1));

    let player = ascii_video(source)
        .mode(*mode)
        .fit_terminal(TERMINAL_FILL)
        .fps(30.0)
        .playing(*playing)
        .looping(true)
        .quantize(6)
        .build();

    div()
        .style(
            Style::flex_col()
                .width(Dimension::Percent(100.0))
                .height(Dimension::Percent(100.0))
                .padding(1.0)
                .gap(1.0)
                .background(Color::BLACK)
                .justify_content(JustifyContent::Center)
                .align_items(AlignItems::Center),
        )
        .child(toolbar(
            *shader_idx,
            set_shader,
            *mode,
            set_mode,
            *playing,
            set_playing,
        ))
        .child(player)
        .child(
            div()
                .style(Style::new().color(Color::rgb(140, 140, 140)))
                .child(text(format!(
                    "Esc / Ctrl-C to quit · GLSL on GPU · {}×{} offscreen · uptime {}s",
                    SHADER_W, SHADER_H, *uptime
                ))),
        )
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou_ui::tui::launch(app)?;
    Ok(())
}
