//! Phase 3 demo: `use_transition` + `use_deferred_value` + signals.
//!
//! Press **+** / **-** to bump a counter — that's the urgent, SYNC-lane
//! work. Press **f** to schedule a **heavy** filter recompute over a
//! synthetic 50 000-item list (we spin ~30 ms of CPU on purpose). Without
//! transitions the counter would stall while the heavy render runs; with
//! `start_transition` the heavy work happens on the TRANSITION lane and is
//! time-sliced through `Reconciler::tick_concurrent`, so the counter stays
//! responsive.
//!
//! The on-screen `is_pending` indicator flips to `…` while a transition is
//! draining and back to a check-mark once it commits.

use std::thread;
use std::time::Duration;

use kou::prelude::*;
use kou::style::{AlignItems, JustifyContent};

/// How many items the synthetic dataset has. Inflating this directly grows
/// the per-render cost.
const N_ITEMS: usize = 50_000;
/// How many milliseconds of synthetic CPU work each filter run pretends to
/// do. Tunes how aggressively a single render hits the budget.
const HEAVY_MS: u64 = 30;

fn pad(d: f32) -> Style {
    Style::new().padding(d)
}

fn box_style(bg: Color) -> Style {
    Style::flex_row()
        .gap(2.0)
        .padding(2.0)
        .align_items(AlignItems::Center)
        .background(bg)
        .color(Color::WHITE)
}

fn button_style(bg: Color) -> Style {
    Style::flex_row()
        .padding(2.0)
        .background(bg)
        .color(Color::WHITE)
        .justify_content(JustifyContent::Center)
        .align_items(AlignItems::Center)
}

fn heavy_filter(threshold: i32) -> usize {
    // Deliberately slow so the user feels the difference between SYNC and
    // TRANSITION rendering — `start_transition` should keep the counter
    // ticking even while this is running.
    thread::sleep(Duration::from_millis(HEAVY_MS));
    let mut hits = 0usize;
    for i in 0..N_ITEMS {
        if (i as i32) % 7 + threshold >= 5 {
            hits += 1;
        }
    }
    hits
}

fn app() -> Element {
    let (count, set_count) = use_state(|| 0i32);
    let (threshold, set_threshold) = use_state(|| 0i32);
    let (is_pending, start) = use_transition();

    // The deferred threshold lags one transition behind the live one — the
    // heavy filter consumes the deferred value so it only recomputes once
    // the transition lane gets airtime.
    let deferred_threshold = use_deferred_value(*threshold);
    let hits = heavy_filter(deferred_threshold);

    div()
        .style(Style::flex_col().padding(1.0).gap(1.0))
        .child(
            div()
                .style(box_style(Color::rgb(40, 40, 60)))
                .child(text(format!("counter: {} (SYNC)", *count)))
                .child(
                    button()
                        .style(button_style(Color::rgb(60, 140, 80)))
                        .on_click({
                            let set_count = set_count.clone();
                            move |_| set_count.update(|n| *n += 1)
                        })
                        .child(text("+")),
                )
                .child(
                    button()
                        .style(button_style(Color::rgb(180, 60, 60)))
                        .on_click({
                            let set_count = set_count.clone();
                            move |_| set_count.update(|n| *n -= 1)
                        })
                        .child(text("-")),
                ),
        )
        .child(
            div()
                .style(box_style(Color::rgb(60, 40, 60)))
                .child(text(format!(
                    "filter threshold: {} (TRANSITION; deferred={}, hits={}; pending: {})",
                    *threshold,
                    deferred_threshold,
                    hits,
                    if is_pending { "…" } else { "✓" },
                )))
                .child(
                    button()
                        .style(button_style(Color::rgb(80, 120, 180)))
                        .on_click({
                            let set_threshold = set_threshold.clone();
                            let start = start.clone();
                            move |_| {
                                let set_threshold = set_threshold.clone();
                                start.run(move || {
                                    set_threshold.update(|t| *t += 1);
                                });
                            }
                        })
                        .child(text("f: heavier filter (TRANSITION)")),
                )
                .child(
                    button()
                        .style(button_style(Color::rgb(80, 80, 80)))
                        .on_click(move |_| {
                            // The same setter without `start.run` — runs on
                            // the DEFAULT lane, which is blocking. Use this
                            // button to feel the difference: the counter
                            // freezes while the heavy filter runs.
                            set_threshold.update(|t| *t -= 1);
                        })
                        .child(text("d: heavier filter (blocking)")),
                ),
        )
        .child(
            div()
                .style(pad(1.0).color(Color::rgb(180, 180, 180)))
                .child(text(
                    "Watch the counter as you press 'f' vs 'd' — TRANSITION work yields to input.",
                )),
        )
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou::tui::launch(app)?;
    Ok(())
}
