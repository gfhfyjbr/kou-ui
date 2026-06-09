# shader

Live GLSL fragment shaders rendered in the terminal.

Three Shadertoy-style shaders (`mainImage`, `iTime`, `iResolution`) are
compiled by `kou-shader` through wgpu's GLSL frontend, drawn offscreen at
384×216 on the GPU, read back and rasterised into terminal cells by the
regular `kou-video` player — so every player feature (modes, sizing,
pause, quantisation) works on shaders unchanged.

```bash
cargo run -p shader --release
```

## Controls

| Input | Action |
|---|---|
| `PLASMA` / `TUNNEL` / `WAVES` | switch shader |
| `HALF` / `BRAILLE` / `ASCII` / `COLOR` | switch rasterisation mode |
| `PAUSE` / `PLAY` | freeze / resume `iTime` |
| `Esc` / `Ctrl-C` | quit |

The footer clock is driven by `use_interval` — one host wake-up per
second through the TUI timer queue, no frame-rate polling.

## Requirements

A GPU adapter visible to wgpu (Metal on macOS, Vulkan/GL elsewhere).
Without one the shader fails to initialise and the example panics with
the compile/adapter diagnostic.
