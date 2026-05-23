//! End-to-end smoke test for the synchronous reconciler + use_state hook.
//!
//! Mounts a `counter`-like component, simulates a click on the increment
//! button by dispatching an event through the `NoOpRenderer`, ticks the
//! reconciler and asserts that the mutations contain a `SetText` for the
//! displayed value.

use kou_core::{EventHandler, NoOpRenderer, Reconciler, button, component, div, text};
use kou_events::{ClickEvent, DomEvent, EventKind, Modifiers, MouseButton};
use kou_hooks::use_state;
use kou_renderer::{HostId, Mutation};
use kou_style::Style;

fn counter_app() -> kou_core::Element {
    let (count, set_count) = use_state(|| 0i32);
    let label = format!("count={}", *count);
    div()
        .style(Style::flex_row())
        .child(
            button()
                .on_click(move |_| set_count.update(|n| *n += 1))
                .child(text("+")),
        )
        .child(div().child(text(label)))
        .build()
}

fn find_click_target(mutations: &[Mutation]) -> Option<HostId> {
    for m in mutations {
        if let Mutation::AttachListener {
            id,
            kind: EventKind::Click,
            ..
        } = m
        {
            return Some(*id);
        }
    }
    None
}

#[test]
fn counter_initial_mount_emits_create_text() {
    let renderer = NoOpRenderer::new();
    let mut rec = Reconciler::new(renderer);
    rec.mount(component(counter_app));

    let muts = &rec.renderer().mutations;
    assert!(
        muts.iter()
            .any(|m| matches!(m, Mutation::CreateText { text, .. } if text == "count=0")),
        "expected initial text 'count=0' in mutations: {muts:#?}"
    );
}

#[test]
fn counter_click_increments_displayed_value() {
    let renderer = NoOpRenderer::new();
    let mut rec = Reconciler::new(renderer);
    rec.mount(component(counter_app));

    let initial_muts = rec.renderer_mut().take_mutations();
    let button_id = find_click_target(&initial_muts).expect("button must have a click listener");

    rec.renderer_mut()
        .push_event(DomEvent::Click(ClickEvent::new(
            button_id,
            MouseButton::Left,
            Modifiers::empty(),
        )));

    let did_work = rec.tick();
    assert!(did_work, "tick must do work after a click event");

    let muts = rec.renderer_mut().take_mutations();
    assert!(
        muts.iter()
            .any(|m| matches!(m, Mutation::SetText { text, .. } if text == "count=1")),
        "expected SetText 'count=1', got: {muts:#?}"
    );
}

#[test]
fn counter_two_clicks_accumulate() {
    let renderer = NoOpRenderer::new();
    let mut rec = Reconciler::new(renderer);
    rec.mount(component(counter_app));

    let initial_muts = rec.renderer_mut().take_mutations();
    let button_id = find_click_target(&initial_muts).unwrap();

    for _ in 0..2 {
        rec.renderer_mut()
            .push_event(DomEvent::Click(ClickEvent::new(
                button_id,
                MouseButton::Left,
                Modifiers::empty(),
            )));
        rec.tick();
    }

    let muts = rec.renderer_mut().take_mutations();
    assert!(
        muts.iter()
            .any(|m| matches!(m, Mutation::SetText { text, .. } if text == "count=2")),
        "expected SetText 'count=2', got: {muts:#?}"
    );
}

// Silence unused imports if reconciler API changes; not strictly needed.
#[allow(dead_code)]
fn _unused() -> EventHandler {
    EventHandler::new(EventKind::Click, |_| {})
}
