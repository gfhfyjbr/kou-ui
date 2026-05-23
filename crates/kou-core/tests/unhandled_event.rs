//! `Renderer::on_unhandled_event` — verifies the "did anyone call
//! `prevent_default()`?" wiring used by TUI's soft-quit-on-Esc.
//!
//! The reconciler must invoke `on_unhandled_event` exactly when **no**
//! listener calls `prevent_default` during the bubble pass — and never
//! otherwise. The renderer's default action (quit on Esc, scroll, …)
//! hangs off that signal.

use std::cell::Cell;

use kou_core::{Element, NoOpRenderer, Reconciler, button, component, div, text};
use kou_events::{
    ClickEvent, DomEvent, EventKind, Key, KeyKind, KeyboardEvent, Modifiers, MouseButton,
};
use kou_renderer::HostId;

thread_local! {
    static PREVENT: Cell<bool> = const { Cell::new(false) };
}

fn root_with_keydown() -> Element {
    div()
        .on_key_down(|event| {
            if PREVENT.with(|c| c.get()) {
                event.prevent_default();
            }
        })
        .child(button().child(text("hi")))
        .build()
}

fn first_keyboard_target(rec: &mut Reconciler<NoOpRenderer>) -> HostId {
    // The `<div>` that owns the keydown listener was the first element
    // created — find it via the mutation transcript.
    rec.renderer_mut()
        .take_mutations()
        .iter()
        .find_map(|m| match m {
            kou_renderer::Mutation::AttachListener {
                id,
                kind: EventKind::KeyDown,
                ..
            } => Some(*id),
            _ => None,
        })
        .expect("root <div> must have a keydown listener attached")
}

#[test]
fn unhandled_event_reaches_renderer_default() {
    PREVENT.with(|c| c.set(false));
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(root_with_keydown));
    let target = first_keyboard_target(&mut rec);

    rec.renderer_mut()
        .push_event(DomEvent::Keyboard(KeyboardEvent::new_minimal(
            KeyKind::Down,
            target,
            Key::Escape,
            Modifiers::empty(),
        )));
    rec.tick();

    assert_eq!(
        rec.renderer().unhandled_events.len(),
        1,
        "an event the listener didn't prevent must reach on_unhandled_event"
    );
}

#[test]
fn prevent_default_blocks_renderer_default() {
    PREVENT.with(|c| c.set(true));
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(root_with_keydown));
    let target = first_keyboard_target(&mut rec);

    rec.renderer_mut()
        .push_event(DomEvent::Keyboard(KeyboardEvent::new_minimal(
            KeyKind::Down,
            target,
            Key::Escape,
            Modifiers::empty(),
        )));
    rec.tick();

    assert!(
        rec.renderer().unhandled_events.is_empty(),
        "prevent_default must suppress the renderer's default action"
    );
}

#[test]
fn event_with_no_listeners_reaches_renderer_default() {
    // A plain button with no key handlers anywhere — keyboard events
    // bubble up and find no `prevent_default` caller, so the renderer's
    // default action should fire.
    PREVENT.with(|c| c.set(false));
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(|| button().child(text("hi")).build()));

    // No keydown listener anywhere → target the click button's host id
    // (any host id works; the reconciler still bubbles and reaches
    // on_unhandled_event when the bubble finds nothing).
    let target = rec
        .renderer_mut()
        .take_mutations()
        .iter()
        .find_map(|m| match m {
            kou_renderer::Mutation::CreateElement { id, .. } => Some(*id),
            _ => None,
        })
        .unwrap();

    rec.renderer_mut()
        .push_event(DomEvent::Keyboard(KeyboardEvent::new_minimal(
            KeyKind::Down,
            target,
            Key::Escape,
            Modifiers::empty(),
        )));
    rec.tick();

    assert_eq!(rec.renderer().unhandled_events.len(), 1);
}

#[test]
fn click_on_handler_still_treated_as_unhandled_if_not_prevented() {
    // A `click` listener that simply runs side-effects without calling
    // `prevent_default()` is not "handling" the click as far as the
    // renderer is concerned — the renderer still gets to run its
    // platform default (no-op on TUI for clicks today, but the wiring
    // must still hold).
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(|| {
        button()
            .on_click(|_event| { /* swallow but don't preventDefault */ })
            .child(text("hi"))
            .build()
    }));
    let target = rec
        .renderer_mut()
        .take_mutations()
        .iter()
        .find_map(|m| match m {
            kou_renderer::Mutation::AttachListener {
                id,
                kind: EventKind::Click,
                ..
            } => Some(*id),
            _ => None,
        })
        .unwrap();

    rec.renderer_mut()
        .push_event(DomEvent::Click(ClickEvent::new(
            target,
            MouseButton::Left,
            Modifiers::empty(),
        )));
    rec.tick();

    assert_eq!(rec.renderer().unhandled_events.len(), 1);
}
