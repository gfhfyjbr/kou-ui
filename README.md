# kou-ui

A React-like UI library for Rust — Fiber reconciler with hooks, a
unified event model and a typed style/layout subset, with pluggable
backend renderers (TUI today, Web and Native next).

Write your component once with `rsx!` (or the builder API) and run it in
a terminal, a browser or a native window — the same component tree, the
same hooks, the same events.

## Crates

| Crate | Description |
|---|---|
| [`kou-ui`](crates/kou-ui)             | Facade crate — re-exports + `kou_ui::tui::launch`, feature flags `tui/web/native`. |
| [`kou-core`](crates/kou-core)         | Brain: `Element`, `Fiber`, arena, scopes, synchronous reconciler, commit. |
| [`kou-renderer`](crates/kou-renderer) | Trait `Renderer` + `Mutation` enum — unification point for every backend. |
| [`kou-events`](crates/kou-events)     | Unified `DomEvent` (Pointer / Click / Keyboard / Focus / Scroll). |
| [`kou-style`](crates/kou-style)       | Typed style subset (box / flex / color / `font_size` …) with chain API. |
| [`kou-layout`](crates/kou-layout)     | Thin wrapper over `taffy` — converts `kou_style::Style` to `taffy::Style`. |
| [`kou-hooks`](crates/kou-hooks)       | `use_state`, `use_effect` (`use_memo` / `use_ref` / `use_context` next). |
| [`kou-tui`](crates/kou-tui)           | Terminal renderer: `crossterm` + own 5×7 bitmap font + half-block / braille / ASCII pixmap rendering. |
| [`kou-video`](crates/kou-video)       | Video player component: pluggable `VideoSource` (GIF, FFmpeg), half-block / braille / ASCII modes. |
| [`kou-shader`](crates/kou-shader)     | GLSL fragment shaders in the terminal — Shadertoy-style sources rendered offscreen via `wgpu`, streamed through `kou-video`. |
| [`kou-signals`](crates/kou-signals)   | Fine-grained reactive primitives (opt-in, à la Solid / Dioxus 0.5+). |
| [`kou-macro`](crates/kou-macro)       | `rsx! { … }` proc-macro. |
| [`kou-web`](crates/kou-web)           | Web renderer (`web-sys` + `wasm-bindgen`). |
| [`kou-native`](crates/kou-native)     | Native renderer (`winit` + `vello`). |

## Quick start

```bash
cargo run -p counter --release   # 3-button counter, bitmap font, mouse-driven
cargo run -p todo --release      # showcase: GLSL header, timers, controlled input
cargo run -p shader --release    # Shadertoy-style GLSL shaders, 4 raster modes
```

The counter renders `−` / value / `+` in the terminal with the bundled
bitmap font. Click with the mouse, `Esc` / `Ctrl-C` to quit.

### GLSL shaders in the terminal

```rust
use kou_shader::use_glsl;
use kou_video::{ascii_video, RenderMode};

const PLASMA: &str = r#"
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    fragColor = vec4(0.5 + 0.5 * cos(iTime + uv.xyx + vec3(0.0, 2.0, 4.0)), 1.0);
}
"#;

fn app() -> kou_ui::Element {
    let shader = use_glsl(PLASMA, 256, 144); // compiled once, rendered on the GPU
    ascii_video(shader)
        .mode(RenderMode::Braille)           // or HalfBlock / ColoredAscii / AsciiGradient
        .fit_terminal(0.9)
        .fps(30.0)
        .build()
}
```

```rust
use kou_ui::prelude::*;

fn counter() -> Element {
    let (count, set_count) = use_state(|| 0i32);
    div()
        .style(Style::flex_row().gap(2.0).padding(1.0))
        .child(button()
            .on_click({ let s = set_count.clone(); move |_| s.update(|n| *n -= 1) })
            .child(text("-")))
        .child(text(format!("{}", *count)))
        .child(button()
            .on_click(move |_| set_count.update(|n| *n += 1))
            .child(text("+")))
        .build()
}

fn main() { kou_ui::tui::launch(counter).unwrap(); }
```

## License

MIT OR Apache-2.0.
