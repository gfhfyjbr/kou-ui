//! `ascii_video` example.
//!
//! Plays a video as ASCII / half-block art inside the terminal. By
//! default it shows a self-contained procedural "plasma" animation —
//! no assets required. Pass a path to a media file on the command
//! line to play that instead; the source decoder (GIF vs. FFmpeg) is
//! picked automatically from the file's magic bytes:
//!
//! ```bash
//! cargo run -p ascii_video --release
//! cargo run -p ascii_video --release -- path/to/clip.gif
//! cargo run -p ascii_video --release -- path/to/clip.mp4
//! ```
//!
//! Controls (mouse-click the buttons):
//!
//! * **HALF / ASCII / COLOR** — switch render mode.
//! * **PAUSE / PLAY** — toggle playback.
//! * **Esc / Ctrl-C** — quit.

use std::env;

use kou_ui::prelude::*;
use kou_ui::style::{AlignItems, Dimension, JustifyContent};
use kou_video::{Frame, RenderMode, VideoHandle, VideoSource, ascii_video, use_video};

/// Fraction of the terminal the player occupies. `0.9` leaves a 10%
/// margin around the picture for the toolbar and the help line.
const TERMINAL_FILL: f32 = 0.9;

// ── Procedural source: animated plasma in HSV-space ───────────────────────

/// Self-contained `VideoSource` that synthesises a 128×128 plasma
/// every time `next_frame()` is called. Each call advances an internal
/// phase by one tick, so the source loops forever and never returns
/// `None` — `reset()` is a no-op (there's nothing to rewind).
struct PlasmaSource {
    width: u32,
    height: u32,
    phase: u32,
}

impl PlasmaSource {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            phase: 0,
        }
    }
}

impl VideoSource for PlasmaSource {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn next_frame(&mut self) -> Option<Frame> {
        let w = self.width;
        let h = self.height;
        let t = self.phase as f32 * 0.08;
        self.phase = self.phase.wrapping_add(1);

        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;

        for y in 0..h {
            for x in 0..w {
                let fx = x as f32 - cx;
                let fy = y as f32 - cy;
                // Sum three sine fields — the classic plasma recipe.
                let v = (fx * 0.13 + t).sin()
                    + (fy * 0.17 + t * 1.3).sin()
                    + ((fx * fx + fy * fy).sqrt() * 0.15 - t * 0.9).sin();
                // Map [-3, 3] → hue in degrees, then HSV → RGB.
                let hue = ((v + 3.0) / 6.0) * 360.0;
                let [r, g, b] = hsv_to_rgb(hue, 0.9, 1.0);
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = r;
                rgba[i + 1] = g;
                rgba[i + 2] = b;
                rgba[i + 3] = 255;
            }
        }
        Some(Frame {
            width: w,
            height: h,
            rgba,
            delay_ms: 33,
        })
    }

    fn reset(&mut self) {
        self.phase = 0;
    }
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    ]
}

// ── Mode-switching toolbar ────────────────────────────────────────────────

fn toolbar(
    current_mode: RenderMode,
    set_mode: Setter<RenderMode>,
    playing: bool,
    set_playing: Setter<bool>,
    current_qbits: u8,
    set_qbits: Setter<u8>,
) -> Element {
    let pill = |label: String, bg: Color, on_click: Box<dyn Fn(&DomEvent<_>)>| -> Element {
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
    };

    let mode_btn = |label: &str, mode: RenderMode| -> Element {
        let active = mode == current_mode;
        let bg = if active {
            Color::rgb(80, 140, 200)
        } else {
            Color::rgb(40, 60, 80)
        };
        let setter = set_mode.clone();
        pill(label.to_string(), bg, Box::new(move |_| setter.set(mode)))
    };

    let qbits_btn = |label: &str, bits: u8| -> Element {
        let active = bits == current_qbits;
        let bg = if active {
            Color::rgb(200, 140, 80)
        } else {
            Color::rgb(70, 50, 30)
        };
        let setter = set_qbits.clone();
        pill(label.to_string(), bg, Box::new(move |_| setter.set(bits)))
    };

    let play_label = if playing { "PAUSE" } else { "PLAY" };
    let play_bg = if playing {
        Color::rgb(180, 80, 80)
    } else {
        Color::rgb(60, 140, 80)
    };
    let play_btn = {
        let setter = set_playing.clone();
        pill(
            play_label.to_string(),
            play_bg,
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
        .child(mode_btn("HALF", RenderMode::HalfBlock))
        .child(mode_btn("ASCII", RenderMode::AsciiGradient))
        .child(mode_btn("COLOR", RenderMode::ColoredAscii))
        .child(mode_btn("BRAIL", RenderMode::Braille))
        .child(div().style(Style::new().width(2.0)).build())
        .child(qbits_btn("TRUE", 8))
        .child(qbits_btn("Q6", 6))
        .child(qbits_btn("Q5", 5))
        .child(qbits_btn("Q4", 4))
        .child(div().style(Style::new().width(2.0)).build())
        .child(play_btn)
        .build()
}

// ── Root component ────────────────────────────────────────────────────────

fn app() -> Element {
    let (mode, set_mode) = use_state(|| RenderMode::HalfBlock);
    let (playing, set_playing) = use_state(|| true);
    let (qbits, set_qbits) = use_state(|| 8u8);

    // Pick a source once and cache it across renders. The CLI arg
    // controls which kind — a real media file (if a path was given) or
    // the built-in plasma fallback (otherwise). `kou_video::open`
    // sniffs the file's magic bytes and routes to `GifSource` or
    // `FfmpegSource` automatically.
    let video: VideoHandle = use_video(|| -> Box<dyn VideoSource> {
        match env::args().nth(1) {
            Some(path) => match kou_video::open(&path) {
                Ok(src) => src,
                Err(err) => {
                    // Failed to load the file — bail out to plasma so
                    // the example always shows *something*. This print
                    // fires inside the alternate screen and is drawn
                    // over immediately; the user-visible diagnostic
                    // comes from the pre-launch check in `main`.
                    eprintln!("kou-video: failed to load `{path}`: {err}. Falling back to plasma.");
                    Box::new(PlasmaSource::new(128, 128))
                }
            },
            None => Box::new(PlasmaSource::new(128, 128)),
        }
    });

    // `use_video`'s init closure currently returns the trait object
    // directly, so we just hand the handle on to the player.
    // The container is left unstyled so the pixmap sits flush inside
    // its layout box — no padding ring around the picture, no
    // off-black fill bleeding past the bitmap.
    let player = ascii_video(video)
        .mode(*mode)
        .fit_terminal(TERMINAL_FILL)
        .fps(60.0)
        .playing(*playing)
        .looping(true)
        .quantize(*qbits)
        .build();

    // Fill the whole terminal viewport and centre the toolbar/player/
    // footer stack on both axes. `Dimension::Percent(100.0)` re-derives
    // from the current terminal size on every render, so the layout
    // re-centres automatically when the window is resized. A solid
    // black fill overrides whatever theme background the host terminal
    // uses, so the picture sits on a neutral, predictable canvas.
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
            *mode,
            set_mode,
            *playing,
            set_playing,
            *qbits,
            set_qbits,
        ))
        .child(player)
        .child(
            div()
                .style(Style::new().color(Color::rgb(140, 140, 140)))
                .child(text(
                    "Esc / Ctrl-C to quit · HALF/ASCII/COLOR — режим, TRUE/Q6/Q5/Q4 — кванты цвета"
                        .to_string(),
                )),
        )
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Validate the CLI path *before* entering the alternate screen —
    // anything printed once the TUI is up is drawn over and lost when
    // the screen is restored. The app still falls back to plasma in
    // the component, but the visible diagnostic has to come from here.
    if let Some(path) = env::args().nth(1) {
        if let Err(err) = kou_video::open(&path) {
            eprintln!("kou-video: failed to load `{path}`: {err}. Falling back to plasma.");
        }
    }
    kou_ui::tui::launch(app)?;
    Ok(())
}
