//! The `ascii_video` component — wires a [`VideoSource`] to a player
//! loop and the [`render`](crate::render) module.
//!
//! ## Hook ownership
//!
//! The component is **structured as a child fiber** via [`provide`] +
//! [`component`]: we wrap an inner function (`ascii_video_inner`) with
//! a unique zero-sized config type and a context provider that hands
//! the inner fiber its [`VideoConfig`]. This isolates the component's
//! hooks from the caller — you can render the player conditionally,
//! mount many of them, and still satisfy rules-of-hooks.
//!
//! Use [`use_video`] in the parent component to memoise the source
//! across renders. Without it, every parent render rebuilds the
//! decoder from scratch (re-reading the GIF, re-opening the FFmpeg
//! context, …).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use kou_core::{Element, component, div, provide};
use kou_hooks::{use_animation_frame_when, use_context, use_ref, use_state};
use kou_style::Style;

use crate::frame::Frame;
use crate::render::{DEFAULT_ASCII_RAMP, RenderMode, render_frame};
use crate::source::{VideoHandle, VideoSource};

/// Frame-rate policy.
#[derive(Clone, Copy, Debug)]
pub enum Fps {
    /// Force a fixed frame rate, ignoring per-frame delay hints.
    Fixed(f32),
    /// Respect each frame's `delay_ms` (the GIF/FFmpeg-suggested cadence).
    Native,
}

/// Configuration captured by the builder and handed to the inner
/// component through [`provide`] / [`use_context`].
#[derive(Clone)]
pub struct VideoConfig {
    pub source: VideoHandle,
    pub cols: Option<u32>,
    pub rows: Option<u32>,
    pub mode: RenderMode,
    pub fps: Fps,
    pub looping: bool,
    pub playing: bool,
    pub ascii_ramp: &'static str,
    pub container_style: Style,
    /// Bits-per-channel preserved after colour quantisation
    /// (1..=8, default 8 = true colour). Lower values trade colour
    /// fidelity for terminal throughput — see
    /// [`AsciiVideoBuilder::quantize`].
    pub quantize_bits: u8,
    /// When `Some(fraction)`, the player stretches to occupy that
    /// fraction of the controlling terminal (clamped to `0.01..=1.0`),
    /// recomputed on every render so the picture follows live resizes
    /// while the animation loop is active. Overrides `cols` / `rows`.
    /// Set via [`AsciiVideoBuilder::fit_terminal`].
    pub fit_terminal_fraction: Option<f32>,
}

impl std::fmt::Debug for VideoConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoConfig")
            .field("cols", &self.cols)
            .field("rows", &self.rows)
            .field("mode", &self.mode)
            .field("fps", &self.fps)
            .field("looping", &self.looping)
            .field("playing", &self.playing)
            .finish_non_exhaustive()
    }
}

/// Builder returned by [`ascii_video`].
#[derive(Debug)]
pub struct AsciiVideoBuilder {
    config: VideoConfig,
}

impl AsciiVideoBuilder {
    /// Target *terminal-cell* width. If omitted, auto-fits to the source
    /// width (one source pixel column per cell — coarse but predictable).
    pub fn cols(mut self, cols: u32) -> Self {
        self.config.cols = Some(cols);
        self
    }

    /// Target *terminal-cell* height. In [`RenderMode::HalfBlock`]
    /// each row holds two pixel rows, so a 40-row player draws 80
    /// pixels vertically.
    pub fn rows(mut self, rows: u32) -> Self {
        self.config.rows = Some(rows);
        self
    }

    /// Auto-fit to the source dimensions, picking sensible defaults for
    /// each render mode (cells = pixels for ASCII modes,
    /// rows = pixels / 2 for half-block).
    pub fn auto_size(mut self) -> Self {
        self.config.cols = None;
        self.config.rows = None;
        self.config.fit_terminal_fraction = None;
        self
    }

    /// Stretch the player to occupy `fraction` of the controlling
    /// terminal, preserving the source's aspect ratio.
    ///
    /// The size is recomputed on every render, so the picture follows
    /// live terminal resizes while the animation loop is running. The
    /// fraction is clamped to `0.01..=1.0`; pass `0.9` for "use most of
    /// the screen but leave room for surrounding widgets".
    ///
    /// Overrides any earlier [`cols`](Self::cols) / [`rows`](Self::rows)
    /// values. Aspect-ratio fitting assumes the typical 2:1 (h:w)
    /// terminal cell — wider/narrower fonts will look mildly stretched.
    pub fn fit_terminal(mut self, fraction: f32) -> Self {
        self.config.fit_terminal_fraction = Some(fraction.clamp(0.01, 1.0));
        self
    }

    pub fn mode(mut self, mode: RenderMode) -> Self {
        self.config.mode = mode;
        self
    }

    pub fn fps(mut self, fps: f32) -> Self {
        self.config.fps = Fps::Fixed(fps);
        self
    }

    /// Use each frame's `delay_ms` as the inter-frame delay — i.e. play
    /// the video at the speed the source asked for.
    pub fn native_fps(mut self) -> Self {
        self.config.fps = Fps::Native;
        self
    }

    pub fn looping(mut self, looping: bool) -> Self {
        self.config.looping = looping;
        self
    }

    pub fn playing(mut self, playing: bool) -> Self {
        self.config.playing = playing;
        self
    }

    /// Override the intensity ramp used by `AsciiGradient` /
    /// `ColoredAscii`. Must be a `&'static str` — the default is
    /// [`DEFAULT_ASCII_RAMP`].
    pub fn ascii_ramp(mut self, ramp: &'static str) -> Self {
        self.config.ascii_ramp = ramp;
        self
    }

    /// Apply additional styling to the outer container (margin, border,
    /// background fill behind transparent pixels, …).
    pub fn container_style(mut self, style: Style) -> Self {
        self.config.container_style = style;
        self
    }

    /// Colour quantisation: how many most-significant bits per RGB
    /// channel survive rasterisation (`1..=8`).
    ///
    /// `8` = true colour, no quantisation, highest fidelity but the
    /// most `SetColor` escape codes per frame — fine for ASCII / blocky
    /// videos, the practical ceiling on detailed half-block frames in
    /// throughput-limited terminals.
    ///
    /// Drop to `5`–`6` for smooth-gradient content (plasma, fluid
    /// sims, gameplay backgrounds): neighbouring cells collapse to the
    /// same colour, the renderer's per-cell ANSI cache deduplicates
    /// the writes, and the half-block / coloured-ASCII paths catch up
    /// to the monochrome path.
    pub fn quantize(mut self, bits: u8) -> Self {
        self.config.quantize_bits = bits.clamp(1, 8);
        self
    }

    /// Build the element tree.
    pub fn build(self) -> Element {
        // `component(...)` needs `Fn + Copy`, so the inner renderer is
        // a plain `fn`. We smuggle the config in through the context
        // system — the inner fiber owns its hooks, the caller owns the
        // builder.
        provide(self.config, vec![component(ascii_video_inner)])
    }
}

/// Entry point. Pair with [`use_video`] in the parent to keep the
/// source alive across renders.
///
/// ```ignore
/// use kou_ui::prelude::*;
/// use kou_video::{ascii_video, use_video, GifSource, RenderMode};
///
/// fn app() -> Element {
///     let source = use_video(|| GifSource::open("demo.gif").unwrap());
///     ascii_video(source)
///         .mode(RenderMode::HalfBlock)
///         .fps(15.0)
///         .looping(true)
///         .build()
/// }
/// ```
pub fn ascii_video(source: VideoHandle) -> AsciiVideoBuilder {
    AsciiVideoBuilder {
        config: VideoConfig {
            source,
            cols: None,
            rows: None,
            mode: RenderMode::default(),
            fps: Fps::Fixed(15.0),
            looping: true,
            playing: true,
            ascii_ramp: DEFAULT_ASCII_RAMP,
            container_style: Style::new(),
            quantize_bits: 8,
            fit_terminal_fraction: None,
        },
    }
}

/// Memoise a [`VideoSource`] across renders.
///
/// Wraps [`use_ref`] so the source is created exactly once per fiber.
/// The returned [`VideoHandle`] can be cloned cheaply (it's an `Rc`)
/// and passed into [`ascii_video`].
pub fn use_video<S, F>(init: F) -> VideoHandle
where
    S: VideoSource,
    F: FnOnce() -> S,
{
    use_ref(move || -> VideoHandle { Rc::new(RefCell::new(Box::new(init()))) }).get()
}

// ── Inner fiber ────────────────────────────────────────────────────────────

fn ascii_video_inner() -> Element {
    let cfg = use_context::<VideoConfig>()
        .expect("ascii_video_inner: no VideoConfig in context (did you call .build()?)");

    // `tick` re-renders the component when the playback head moves.
    // The value itself isn't used — we just need a `set_state` to
    // poke the reconciler from inside the animation callback.
    let (_tick, set_tick) = use_state(|| 0u64);
    let current_frame = use_ref(|| -> Option<Frame> { None });
    let last_advance = use_ref(Instant::now);

    // First-frame priming: pull one frame synchronously on first
    // render so the user sees content immediately instead of an empty
    // box for ~16 ms.
    if current_frame.borrow().is_none() {
        let mut source = cfg.source.borrow_mut();
        if let Some(frame) = source.next_frame() {
            current_frame.set(Some(frame));
            last_advance.set(Instant::now());
        }
    }

    // Playback loop. While `playing == true`, the host calls back on
    // every animation frame (~16 ms on TUI). We advance the playhead
    // only when the configured inter-frame delay has elapsed —
    // *but* we always bump `tick` so the host re-arms the next
    // callback. `use_animation_frame_when` only re-schedules itself
    // when the component re-renders, and the only thing that triggers
    // that re-render from inside the callback is a state update. The
    // reconciler diffs the produced tree, so idle ticks where the
    // frame didn't change are nearly free at the host-mutation level.
    {
        let source = cfg.source.clone();
        let current_frame_for_cb = current_frame.clone();
        let last_advance_for_cb = last_advance.clone();
        let setter = set_tick.clone();
        let fps = cfg.fps;
        let looping = cfg.looping;
        use_animation_frame_when(cfg.playing, move |_elapsed_ms| {
            let interval_ms = inter_frame_delay(fps, &current_frame_for_cb);
            let waited = last_advance_for_cb.borrow().elapsed().as_secs_f64() * 1000.0;
            if let Some(overshoot_ms) = pacing_advance(waited, interval_ms) {
                let next_frame = {
                    let mut s = source.borrow_mut();
                    let mut f = s.next_frame();
                    if f.is_none() && looping {
                        s.reset();
                        f = s.next_frame();
                    }
                    f
                };
                if let Some(frame) = next_frame {
                    current_frame_for_cb.set(Some(frame));
                    // Backdate the playhead by the overshoot instead of
                    // resetting it to `now`: the host only ticks every
                    // ~16 ms, so discarding the overshoot rounds every
                    // interval up to a whole tick and plays fps(60) at
                    // roughly half speed.
                    last_advance_for_cb
                        .set(Instant::now() - Duration::from_secs_f64(overshoot_ms / 1000.0));
                }
            }
            // Always re-arm the frame loop. See the note above.
            setter.update(|t| *t = t.wrapping_add(1));
        });
    }

    // Resolve the target grid once we know either the cached frame
    // size or the source's natural dimensions.
    let frame_borrow = current_frame.borrow();
    let frame = match &*frame_borrow {
        Some(f) => f,
        None => return div().style(cfg.container_style.clone()).build(),
    };

    let (cols, rows) = resolve_grid(frame, &cfg);
    let inner = render_frame(
        frame,
        cols,
        rows,
        cfg.mode,
        cfg.ascii_ramp,
        cfg.quantize_bits,
    );

    div()
        .style(cfg.container_style.clone())
        .child(inner)
        .build()
}

fn inter_frame_delay(fps: Fps, current_frame: &kou_hooks::Ref<Option<Frame>>) -> f64 {
    match fps {
        Fps::Fixed(rate) => {
            let r = rate.max(0.1);
            1000.0 / r as f64
        }
        Fps::Native => current_frame
            .borrow()
            .as_ref()
            .map(|f| f.delay_ms.max(10) as f64)
            .unwrap_or(66.0),
    }
}

/// Pure pacing decision: given how long we have `waited_ms` since the
/// last advance and the configured `interval_ms`, return `None` to keep
/// holding the current frame, or `Some(overshoot_ms)` to advance.
///
/// The overshoot — how far past the interval the host tick landed — is
/// carried into the next period by the caller, so the ~16 ms tick
/// granularity doesn't round every interval up to a whole tick. It is
/// clamped to one interval so a long stall (window hidden, debugger,
/// slow decode) can't trigger a burst of catch-up frames afterwards.
fn pacing_advance(waited_ms: f64, interval_ms: f64) -> Option<f64> {
    if waited_ms < interval_ms {
        return None;
    }
    Some((waited_ms - interval_ms).clamp(0.0, interval_ms))
}

/// Decide how many terminal cells we render to.
///
/// Precedence:
///
/// 1. `fit_terminal_fraction` — aspect-aware fill of the current
///    terminal, re-evaluated on every render so live resizes apply.
/// 2. Explicit `(cols, rows)` from the builder.
/// 3. The source's natural pixel dimensions, halving the row count in
///    [`RenderMode::HalfBlock`] (each terminal row holds two pixel rows).
fn resolve_grid(frame: &Frame, cfg: &VideoConfig) -> (u32, u32) {
    if let Some(fraction) = cfg.fit_terminal_fraction {
        return fit_grid_to_terminal(frame, fraction);
    }
    let cols = cfg.cols.unwrap_or_else(|| match cfg.mode {
        RenderMode::Braille => frame.width.div_ceil(2).max(1),
        _ => frame.width.max(1),
    });
    let rows = cfg.rows.unwrap_or_else(|| match cfg.mode {
        RenderMode::HalfBlock => frame.height.div_ceil(2).max(1),
        RenderMode::Braille => frame.height.div_ceil(4).max(1),
        RenderMode::AsciiGradient | RenderMode::ColoredAscii => frame.height.max(1),
    });
    (cols.max(1), rows.max(1))
}

/// Largest `(cols, rows)` cell grid that fits inside `fraction` of the
/// terminal while preserving the source's pixel aspect ratio.
///
/// A typical terminal cell renders ~2× tall as wide, so one cell row of
/// `rows` cells covers `rows * 2 * cell_w` of vertical space against
/// `cols * cell_w` horizontal. Matching `video_h / video_w` therefore
/// requires `rows / cols == (video_h / video_w) / 2`. We try filling
/// the width first, then fall back to filling the height if the derived
/// row count overflows the budget. The mode (half-block vs. ASCII)
/// doesn't change the *visual* aspect — only how many source pixels we
/// can pack into each cell — so the formula is the same for all modes.
fn fit_grid_to_terminal(frame: &Frame, fraction: f32) -> (u32, u32) {
    // Typical h:w of a terminal cell. Most monospace fonts (iTerm2,
    // Alacritty, Kitty, default Terminal.app) sit close to 2:1; users
    // with narrow/wide fonts will see mild stretching.
    const CELL_ASPECT_H_TO_W: f32 = 2.0;

    let (term_cols, term_rows) = kou_tui::terminal_size();
    let budget_cols = ((term_cols as f32 * fraction).floor() as u32).max(1);
    let budget_rows = ((term_rows as f32 * fraction).floor() as u32).max(1);

    let video_w = frame.width.max(1) as f32;
    let video_h = frame.height.max(1) as f32;
    let target_rows_per_col = (video_h / video_w) / CELL_ASPECT_H_TO_W;

    let rows_from_width = (budget_cols as f32 * target_rows_per_col).floor() as u32;
    if rows_from_width <= budget_rows {
        return (budget_cols, rows_from_width.max(1));
    }
    let cols_from_height = (budget_rows as f32 / target_rows_per_col).floor() as u32;
    (cols_from_height.max(1), budget_rows)
}

#[cfg(test)]
mod tests {
    use super::pacing_advance;

    #[test]
    fn holds_until_interval_elapses() {
        assert_eq!(pacing_advance(10.0, 16.0), None);
        assert_eq!(pacing_advance(15.9, 16.0), None);
    }

    #[test]
    fn advance_carries_the_overshoot() {
        assert_eq!(pacing_advance(16.0, 16.0), Some(0.0));
        assert_eq!(pacing_advance(20.0, 16.0), Some(4.0));
    }

    #[test]
    fn overshoot_is_clamped_to_one_interval() {
        // A 200 ms stall must not bank 11 intervals of catch-up frames.
        assert_eq!(pacing_advance(200.0, 16.0), Some(16.0));
    }

    /// Regression: a 60 fps video driven by a ~16 ms host tick. With the
    /// overshoot carried into the next period the long-run rate stays at
    /// ~60 fps; the old reset-to-`now` pacing rounded every interval up
    /// to two ticks and played at ~31 fps (half speed).
    #[test]
    fn sixty_fps_on_sixteen_ms_ticks_does_not_halve() {
        let interval_ms = 1000.0 / 60.0;
        let tick_ms = 16.0;
        let mut now_ms = 0.0_f64;
        let mut last_advance_ms = 0.0_f64;
        let mut advanced = 0u32;
        for _ in 0..600 {
            now_ms += tick_ms;
            if let Some(overshoot_ms) = pacing_advance(now_ms - last_advance_ms, interval_ms) {
                advanced += 1;
                last_advance_ms = now_ms - overshoot_ms;
            }
        }
        // 600 ticks × 16 ms = 9.6 s → ideal is ~576 frames; the old
        // behaviour managed only ~300.
        assert!(
            (550..=600).contains(&advanced),
            "advanced {advanced} frames over 9.6 s, expected ~576"
        );
    }
}
