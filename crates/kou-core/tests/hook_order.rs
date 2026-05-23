//! Rules-of-hooks enforcement: changing the hook layout between renders is
//! programmer error. The runtime catches it with a debug assertion that
//! names the offending slot.

use std::cell::Cell;
use std::rc::Rc;

use kou_core::{Element, NoOpRenderer, Reconciler, component, div, text};
use kou_events::{ClickEvent, DomEvent, EventKind, Modifiers, MouseButton};
use kou_hooks::use_state;
use kou_renderer::{HostId, Mutation};

/// Trigger the dirty scope to render again so we get a second render under
/// test conditions.
fn click_first_listener(reconciler: &mut Reconciler<NoOpRenderer>) {
    let initial_mutations = reconciler.renderer_mut().take_mutations();
    let target = initial_mutations
        .iter()
        .find_map(|mutation| match mutation {
            Mutation::AttachListener {
                id,
                kind: EventKind::Click,
                ..
            } => Some(*id),
            _ => None,
        })
        .expect("first render must register a click listener");
    reconciler
        .renderer_mut()
        .push_event(DomEvent::Click(ClickEvent::new(
            target as HostId,
            MouseButton::Left,
            Modifiers::empty(),
        )));
    reconciler.tick();
}

#[test]
fn stable_hook_order_renders_cleanly() {
    fn stable_app() -> Element {
        let (count, set_count) = use_state(|| 0i32);
        div()
            .child(
                div()
                    .on_click(move |_| set_count.update(|n| *n += 1))
                    .child(text(format!("count={}", *count))),
            )
            .build()
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(stable_app));
    click_first_listener(&mut reconciler);
    let mutations = reconciler.renderer_mut().take_mutations();
    assert!(
        mutations
            .iter()
            .any(|m| matches!(m, Mutation::SetText { text, .. } if text == "count=1")),
        "expected second render to update text, got {mutations:#?}",
    );
}

#[test]
#[should_panic(expected = "rules of hooks violation")]
fn changing_hook_count_panics_in_debug() {
    let render_index = Rc::new(Cell::new(0u32));

    // Closure-based component: the first render uses one hook, the second
    // adds an extra one (a classic rules-of-hooks violation).
    let render_index_clone = render_index.clone();
    let app = move || -> Element {
        let (count, set_count) = use_state(|| 0i32);
        let current = render_index_clone.get();
        render_index_clone.set(current + 1);
        if current >= 1 {
            // Extra hook only on subsequent renders — must trip the assert.
            let _ = use_state(|| "second hook".to_owned());
        }
        div()
            .on_click(move |_| set_count.update(|n| *n += 1))
            .child(text(format!("count={}", *count)))
            .build()
    };
    // Convert the closure into a component via the leak-on-purpose pattern:
    // tests only run once, and `kou_core::component` requires `Copy + 'static`.
    let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(app));
    fn make_static(render: &'static dyn Fn() -> Element) -> impl Fn() -> Element + Copy + 'static {
        move || render()
    }
    let stable = make_static(leaked);

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(stable));
    click_first_listener(&mut reconciler);
}
