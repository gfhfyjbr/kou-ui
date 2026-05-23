//! Absolute-positioning + animation smoke test: toast + modal overlay.
//!
//! Two trigger buttons sit in the main page. One pops a small toast that
//! slides in from the top-right corner using `use_animation_frame_when`;
//! pressing the same button again reverses the slide. The other opens a
//! fixed-size modal dialog parked by explicit `top` / `left` offsets.
//! Both layers use `z-index` to stack above the page.
//!
//! Demonstrates four pieces of the layout / scheduler stack working
//! together:
//!   * `Style::fixed()` — taking a node out of the in-flow column.
//!   * `.top()` / `.right()` — anchoring to the viewport's top-right
//!     corner (independent of the page's padding / flex-flow).
//!   * `.z_index(n)` — painting above siblings.
//!   * `use_animation_frame_when` — frame-by-frame state updates routed
//!     through the TUI host runtime, with an ease-out cubic curve.
//!
//! The slide goes from `right = -TOAST_WIDTH` (fully off-screen, only the
//! east edge of the viewport visible) to `right = TOAST_MARGIN` (parked
//! two cells in) over `ANIM_MS` milliseconds, then reverses on close.

use std::time::Duration;

use kou_ui::events::{DomEvent, Key, KeyKind};
use kou_ui::prelude::*;
use kou_ui::style::{AlignItems, AlignSelf, Dimension, JustifyContent};
use kou_ui::tui::LaunchOptions;

const PAGE_BG: Color = Color::rgb(20, 20, 30);
const SURFACE: Color = Color::rgb(40, 40, 60);
const SURFACE_BORDER: Color = Color::rgb(120, 120, 160);
const TOAST_BG: Color = Color::rgb(60, 140, 80);

/// Width of the toast pill in terminal cells. Used both to size the box
/// and to compute the "off-screen" parking position (`right = -width`).
const TOAST_WIDTH: f32 = 18.0;
/// Final inset from the viewport's right edge.
const TOAST_MARGIN: f32 = 2.0;
/// Slide duration in milliseconds. ~220 ms reads as snappy without
/// missing frames at the 16-ms TUI poll cadence.
const ANIM_MS: f64 = 220.0;

/// Toast lifecycle: whether the user wants it visible, where the slide is
/// in the [0..1] interval, and how the next animation frame should
/// interpret a flip of `open`.
#[derive(Clone, Copy, Debug)]
struct ToastState {
    /// User intent — flipped by the "Toggle toast" button.
    open: bool,
    /// Animation progress: 0 = parked off-screen, 1 = fully docked.
    progress: f32,
}

impl ToastState {
    const fn new() -> Self {
        Self {
            open: false,
            progress: 0.0,
        }
    }

    /// `true` while the slide is still in motion — i.e. progress hasn't
    /// reached the target dictated by `open` yet.
    fn animating(self) -> bool {
        if self.open {
            self.progress < 1.0
        } else {
            self.progress > 0.0
        }
    }
}

/// Ease-out cubic: starts fast, settles smoothly. Good fit for a
/// "something just happened, look here" affordance — the box lands
/// rather than crashes.
fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn overlay_app() -> Element {
    let (toast, set_toast) = use_state(ToastState::new);
    let (modal_open, set_modal_open) = use_state(|| false);

    let toggle_toast = {
        let set_toast = set_toast.clone();
        move |_event: &DomEvent<_>| {
            set_toast.update(|s| s.open = !s.open);
        }
    };

    // Drive the slide. While the toast is mid-flight, request a host
    // callback every frame; each callback advances `progress` by the
    // wall-clock delta since the previous one, so the slide takes
    // `ANIM_MS` regardless of how fast (or slow) the host loop is
    // running. When progress hits the target, `animating()` flips to
    // false and the frame loop unwinds.
    //
    // `last_elapsed` is a render-stable cell that stores the previous
    // callback's `elapsed_ms`. The hook resets its internal `start_at`
    // when `animating()` flips from false to true, so on the first
    // callback of a fresh run `elapsed_ms` is small; we detect that by
    // comparing against `last_elapsed` and treating "elapsed < last"
    // as the start of a new animation (`dt = elapsed_ms`).
    let last_elapsed = use_ref(|| 0.0f64);
    {
        let set_toast = set_toast.clone();
        let last_elapsed = last_elapsed.clone();
        use_animation_frame_when(toast.animating(), move |elapsed_ms| {
            let prev = last_elapsed.get();
            let dt_ms = if elapsed_ms >= prev {
                elapsed_ms - prev
            } else {
                // animation just restarted — measure from zero.
                elapsed_ms
            };
            last_elapsed.set(elapsed_ms);
            let step = (dt_ms / ANIM_MS) as f32;
            let set_toast = set_toast.clone();
            set_toast.update(move |s| {
                // Read `s.open` (the live state) instead of capturing it
                // at render time: if the user re-toggles mid-animation
                // we still respect the latest intent.
                if s.open {
                    s.progress = (s.progress + step).min(1.0);
                } else {
                    s.progress = (s.progress - step).max(0.0);
                }
            });
        });
    }

    let open_modal = {
        let set_modal_open = set_modal_open.clone();
        move |_event: &DomEvent<_>| set_modal_open.set(true)
    };

    let close_modal = {
        let set_modal_open = set_modal_open.clone();
        move |_event: &DomEvent<_>| set_modal_open.set(false)
    };

    // Esc handler: if the modal is open, dismiss it and tell the
    // renderer the event has been handled. The renderer's default
    // action for an "unhandled" bare Esc is to quit the app — so
    // calling `prevent_default()` keeps us alive. If the modal is
    // already closed, we don't touch the event and the renderer goes
    // through with the quit, matching the user's intent.
    let escape_handler = {
        let set_modal_open = set_modal_open.clone();
        let modal_is_open = *modal_open;
        move |event: &DomEvent<_>| {
            if let DomEvent::Keyboard(ke) = event
                && ke.kind == KeyKind::Down
                && matches!(ke.key, Key::Escape)
                && modal_is_open
            {
                set_modal_open.set(false);
                event.prevent_default();
            }
        }
    };

    // Compute the toast's eased position. Off-screen parking is
    // `-TOAST_WIDTH`; final inset is `+TOAST_MARGIN`. The eased
    // progress drives `right` smoothly between them.
    let eased = ease_out_cubic(toast.progress);
    let right_offset = -TOAST_WIDTH + eased * (TOAST_MARGIN + TOAST_WIDTH);

    // Hide the toast entirely once the slide-out has finished — keeps
    // the layout clean and avoids painting a zero-width box.
    let toast_visible = toast.open || toast.progress > 0.0;

    div()
        .style(
            Style::flex_col()
                // Marking the root `relative` is what lets `absolute`
                // descendants anchor to *this* div instead of the
                // viewport. `fixed` ignores this and goes straight to
                // the viewport — that's how the toast clips to the
                // corner regardless of where in the tree it sits.
                //
                // The kou-tui framework root is itself a centred flex
                // column, so a naive page <div> would shrink to fit
                // its longest line and float in the middle of the
                // terminal. Two overrides keep the page edge-to-edge:
                //   * `align_self: Stretch` — fills the cross axis
                //     (horizontal in flex_col), beating the parent's
                //     `align_items: Center`.
                //   * `flex_grow: 1` — claims all remaining main-axis
                //     space (vertical), beating the parent's
                //     `justify_content: Center` distribution.
                .relative()
                .align_self(AlignSelf::Stretch)
                .flex_grow(1.0)
                .padding(2)
                .gap(1.0)
                .align_items(AlignItems::Start)
                .background(PAGE_BG)
                .color(Color::WHITE),
        )
        // Esc must reach this listener before the renderer's
        // "unhandled Esc → quit" default fires. Keyboard events with no
        // focused node target the renderer root and bubble up the fiber
        // tree, so attaching here is enough — no need to wire it onto
        // every interactive child.
        .on_key_down(escape_handler)
        .child(text("Overlay demo"))
        .child(text("Click a button to pop the layer."))
        .child(
            div()
                .style(Style::flex_row().gap(2.0))
                .child(button().on_click(toggle_toast).child(text("Toggle toast")))
                .child(button().on_click(open_modal).child(text("Open modal"))),
        )
        .child(text("(page text under any overlay stays clickable)"))
        // ── Toast layer ─────────────────────────────────────────
        // `fixed` + `top(1) right(<animated>)` pins the box one row
        // below the top of the viewport, sliding horizontally as
        // `right_offset` is driven by the animation hook above.
        // A high `z_index` keeps it above the page but below the modal.
        .child(if toast_visible {
            Some(
                div()
                    .style(
                        Style::flex_row()
                            .absolute()
                            .top(1)
                            .right(right_offset)
                            .width(Dimension::Length(TOAST_WIDTH))
                            .padding_x(2)
                            .padding_y(0)
                            .background(TOAST_BG)
                            .color(Color::WHITE)
                            .z_index(50),
                    )
                    .child(text("[toast] Saved!"))
                    .into_element(),
            )
        } else {
            None
        })
        // ── Modal layer ─────────────────────────────────────────
        // Full-viewport backdrop (`fixed` + inset 0) dims the page,
        // and a centred dialog floats above it. Clicking the
        // backdrop dismisses; clicks inside the dialog stop on the
        // dialog's own handlers without bubbling.
        .child(if *modal_open {
            Some(
                div()
                    .style(
                        Style::flex_col()
                            .fixed()
                            .top(0)
                            .right(0)
                            .bottom(0)
                            .left(0)
                            .background(Color::rgba(0, 0, 0, 160))
                            .justify_content(JustifyContent::Center)
                            .align_items(AlignItems::Center)
                            .z_index(100),
                    )
                    .on_click(close_modal.clone())
                    .child(
                        div()
                            .style(
                                Style::flex_col()
                                    .width(Dimension::Length(40.0))
                                    .padding(2)
                                    .gap(1.0)
                                    .background(SURFACE)
                                    .color(Color::WHITE)
                                    .border_width(1)
                                    .border_color(SURFACE_BORDER)
                                    .justify_content(JustifyContent::Center)
                                    .align_items(AlignItems::Center),
                            )
                            .child(text("== Modal =="))
                            .child(text("Click Close or the backdrop."))
                            .child(button().on_click(close_modal).child(text("Close"))),
                    )
                    .into_element(),
            )
        } else {
            None
        })
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 120 Hz: 8 ms per frame. The frame-pacing logic in `TuiRenderer`
    // keeps each loop iteration capped at this duration, so a typical
    // animation kicks out ~120 callback / render / paint passes per
    // second instead of the ~60 the default `poll_timeout` produces.
    //
    // The terminal still has to render the cells we ship to it; on a
    // terminal that can't keep up the extra frames are coalesced by
    // crossterm's stdout buffer. If `cargo run` feels CPU-heavy,
    // bump back to `LaunchOptions::default()` (16 ms / 60 Hz).
    kou_ui::tui::launch_with_options(
        overlay_app,
        LaunchOptions {
            poll_timeout: Duration::from_millis(4),
            ..LaunchOptions::default()
        },
    )?;
    Ok(())
}
