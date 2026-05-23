//! Phase 3 demo: `use_transition` + `use_deferred_value` + Suspense.
//!
//! Press **+** / **-** to bump a counter — that's the urgent, SYNC-lane
//! work. Press **f** or **d** to nudge a threshold that drives a
//! deliberately-slow filter over a synthetic 50 000-item list (we sleep
//! ~150 ms in the worker thread on purpose).
//!
//! The heavy work runs **off the UI thread** through
//! [`use_suspense_resource`], and a [`suspense`] boundary swaps in a
//! "computing…" fallback while the worker is in flight. The counter keeps
//! ticking the whole time — neither button can ever freeze the UI again.
//!
//! The two threshold buttons differ in lane only. **f** uses
//! `start_transition` (TRANSITION lane → `is_pending` flips on during the
//! wait, and `*threshold` only updates on screen after the transition
//! drains). **d** uses the default blocking DEFAULT lane (no indicator,
//! `*threshold` updates immediately).

use std::thread;
use std::time::Duration;

use kou_ui::prelude::*;
use kou_ui::style::{AlignItems, JustifyContent};
use kou_ui::{ComponentElement, Element};

const N_ITEMS: usize = 50_000;
const HEAVY_MS: u64 = 150;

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
    thread::sleep(Duration::from_millis(HEAVY_MS));
    let mut hits = 0usize;
    for i in 0..N_ITEMS {
        if (i as i32) % 7 + threshold >= 5 {
            hits += 1;
        }
    }
    hits
}

/// Standalone component that drives a single `use_suspense_resource` call.
///
/// Lifted out of `app()` so its hook tape and the worker generation it
/// owns are isolated from the rest of the UI — and so the surrounding
/// `suspense()` boundary actually sees it as a descendant in the
/// reconciler's eyes.
fn hits_widget(threshold: i32) -> Element {
    use std::any::TypeId;
    use std::rc::Rc;

    // Marker so every `hits_widget()` call produces the same component
    // type id and re-renders reuse the same fiber.
    struct HitsMarker;

    let render: Rc<dyn Fn() -> Element> = Rc::new(move || {
        let hits = use_suspense_resource(threshold, heavy_filter);
        match hits {
            AsyncValue::Loading => text(""),
            AsyncValue::Ready(value) => text(format!("hits={value}")),
        }
    });

    Element::Component(Box::new(ComponentElement {
        type_id: TypeId::of::<HitsMarker>(),
        debug_name: "HitsWidget",
        render,
        key: None,
    }))
}

/// "Wrong way" — runs `heavy_filter` synchronously inside the render
/// function. `use_memo` caches the result so unrelated re-renders skip the
/// work, but **every change to `threshold` blocks the UI thread for
/// `HEAVY_MS`** while heavy_filter runs.
///
/// Contrast with [`hits_widget`], which spawns the same work on a worker
/// thread and never blocks.
fn blocking_hits_widget(threshold: i32) -> Element {
    use std::any::TypeId;
    use std::rc::Rc;

    struct BlockingMarker;

    let render: Rc<dyn Fn() -> Element> = Rc::new(move || {
        let hits = use_memo(threshold, move || heavy_filter(threshold));
        text(format!("blocking hits={hits}"))
    });

    Element::Component(Box::new(ComponentElement {
        type_id: TypeId::of::<BlockingMarker>(),
        debug_name: "BlockingHitsWidget",
        render,
        key: None,
    }))
}

fn app() -> Element {
    let (count, set_count) = use_state(|| 0i32);
    let (threshold, set_threshold) = use_state(|| 0i32);
    let (blocking_threshold, set_blocking_threshold) = use_state(|| 0i32);
    let (is_pending, start) = use_transition();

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
                    "filter threshold: {} (pending: {})",
                    *threshold,
                    if is_pending { "..." } else { "ok" },
                )))
                .child(suspense(|| text("[computing...]"), {
                    let current = *threshold;
                    move || vec![hits_widget(current)]
                }))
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
                            set_threshold.update(|t| *t -= 1);
                        })
                        .child(text("d: heavier filter (blocking)")),
                ),
        )
        .child(
            div()
                .style(box_style(Color::rgb(80, 40, 40)))
                .child(text(format!(
                    "blocking threshold: {}",
                    *blocking_threshold,
                )))
                .child(blocking_hits_widget(*blocking_threshold))
                .child(
                    button()
                        .style(button_style(Color::rgb(180, 80, 80)))
                        .on_click(move |_| {
                            set_blocking_threshold.update(|t| *t += 1);
                        })
                        .child(text("B: blocking-render heavy filter")),
                ),
        )
        .child(
            div()
                .style(pad(1.0).color(Color::rgb(180, 180, 180)))
                .child(text(
                    "f/d use a worker thread (Suspense). B runs heavy_filter in render — UI freezes for ~150ms per click.",
                )),
        )
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou_ui::tui::launch(app)?;
    Ok(())
}
