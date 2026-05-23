//! `use_memo` and `use_ref` semantics.

use std::cell::Cell;
use std::rc::Rc;

use kou_core::{Element, NoOpRenderer, Reconciler, component, div, text};
use kou_events::{ClickEvent, DomEvent, EventKind, Modifiers, MouseButton};
use kou_hooks::{use_memo, use_ref, use_state};
use kou_renderer::{HostId, Mutation};

fn first_click_target(reconciler: &Reconciler<NoOpRenderer>) -> HostId {
    reconciler
        .renderer()
        .mutations
        .iter()
        .find_map(|mutation| match mutation {
            Mutation::AttachListener {
                id,
                kind: EventKind::Click,
                ..
            } => Some(*id),
            _ => None,
        })
        .expect("expected a click listener after mount")
}

fn click(reconciler: &mut Reconciler<NoOpRenderer>, target: HostId) {
    reconciler
        .renderer_mut()
        .push_event(DomEvent::Click(ClickEvent::new(
            target,
            MouseButton::Left,
            Modifiers::empty(),
        )));
    reconciler.tick();
}

fn make_component<F>(render: F) -> impl Fn() -> Element + Copy + 'static
where
    F: Fn() -> Element + 'static,
{
    let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render));
    move || leaked()
}

#[test]
fn use_memo_recomputes_only_when_deps_change() {
    let compute_count = Rc::new(Cell::new(0u32));
    let compute_count_for_app = compute_count.clone();

    let app = make_component(move || -> Element {
        let (count, set_count) = use_state(|| 0i32);
        let parity = *count % 2;
        let compute_handle = compute_count_for_app.clone();
        let doubled = use_memo((parity,), move || {
            compute_handle.set(compute_handle.get() + 1);
            parity * 2
        });
        div()
            .on_click(move |_| set_count.update(|n| *n += 1))
            .child(text(format!("doubled={doubled}")))
            .build()
    });

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    let target = first_click_target(&reconciler);
    assert_eq!(compute_count.get(), 1, "first mount must run compute once");

    // count: 0 → 1, parity 0 → 1, deps changed → recompute.
    click(&mut reconciler, target);
    assert_eq!(compute_count.get(), 2, "parity flip must trigger recompute");

    // count: 1 → 2, parity 1 → 0, deps changed → recompute.
    click(&mut reconciler, target);
    assert_eq!(
        compute_count.get(),
        3,
        "second parity flip must recompute too"
    );
}

#[test]
fn use_memo_skips_when_deps_unchanged() {
    let compute_count = Rc::new(Cell::new(0u32));
    let compute_count_for_app = compute_count.clone();

    let app = make_component(move || -> Element {
        let (count, set_count) = use_state(|| 0i32);
        // Constant deps tuple — compute must run exactly once.
        let compute_handle = compute_count_for_app.clone();
        let memo = use_memo((), move || {
            compute_handle.set(compute_handle.get() + 1);
            42i32
        });
        div()
            .on_click(move |_| set_count.update(|n| *n += 1))
            .child(text(format!("count={} memo={memo}", *count)))
            .build()
    });

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    let target = first_click_target(&reconciler);
    assert_eq!(compute_count.get(), 1);

    click(&mut reconciler, target);
    click(&mut reconciler, target);
    click(&mut reconciler, target);
    assert_eq!(
        compute_count.get(),
        1,
        "constant deps must not re-run the compute"
    );
}

#[test]
fn use_ref_persists_across_renders() {
    let observed = Rc::new(Cell::new(0u32));
    let observed_for_app = observed.clone();

    let app = make_component(move || -> Element {
        let (count, set_count) = use_state(|| 0i32);
        let counter_ref = use_ref(|| 100u32);
        observed_for_app.set(counter_ref.get());
        counter_ref.set(counter_ref.get() + 1);
        div()
            .on_click(move |_| set_count.update(|n| *n += 1))
            .child(text(format!("count={}", *count)))
            .build()
    });

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    let target = first_click_target(&reconciler);
    assert_eq!(observed.get(), 100, "first render sees initial value");

    click(&mut reconciler, target);
    assert_eq!(
        observed.get(),
        101,
        "second render sees the bump from the previous render"
    );

    click(&mut reconciler, target);
    assert_eq!(observed.get(), 102, "third render sees another bump");
}
