//! Component-render panics must not bring down the reconciler.

use std::cell::Cell;
use std::rc::Rc;

use kou_core::{Element, FiberFlags, FiberKind, NoOpRenderer, Reconciler, component, div, text};
use kou_hooks::use_state;
use kou_renderer::Mutation;

#[test]
fn panicking_component_yields_empty_fragment_and_sets_flag() {
    fn boom() -> Element {
        panic!("boom from a component");
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());

    // Suppress the default panic hook output to keep the test log clean.
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    reconciler.mount(component(boom));
    std::panic::set_hook(previous_hook);

    // No host nodes were created — boom returned an empty fragment.
    let mutations = reconciler.renderer_mut().take_mutations();
    assert!(
        !mutations.iter().any(|m| matches!(
            m,
            Mutation::CreateElement { .. } | Mutation::CreateText { .. }
        )),
        "panicking render must not emit host mutations: {mutations:#?}",
    );

    // The component fiber must carry DID_ERROR.
    let root = reconciler.root.expect("mounted");
    assert!(matches!(
        reconciler.arena[root].kind,
        FiberKind::Component { .. }
    ));
    assert!(
        reconciler.arena[root].flags.contains(FiberFlags::DID_ERROR),
        "component fiber missing DID_ERROR flag",
    );
}

#[test]
fn panic_in_sibling_does_not_kill_neighbours() {
    let panicked = Rc::new(Cell::new(false));
    let panicked_for_app = panicked.clone();

    let healthy = || -> Element { text("alive") };

    let bomb_factory = {
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            let (count, _setter) = use_state(|| 0u32);
            if !panicked_for_app.get() {
                panicked_for_app.set(true);
                panic!("first render panic");
            }
            text(format!("ok #{}", *count))
        }));
        move || leaked()
    };

    fn shell(child: Element) -> Element {
        div().child(child).build()
    }

    let app = {
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            div()
                .child(shell(component(healthy)))
                .child(shell(component(bomb_factory)))
                .build()
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    reconciler.mount(component(app));
    std::panic::set_hook(previous_hook);

    let mutations = reconciler.renderer_mut().take_mutations();
    // The healthy sibling's text must still have been created.
    assert!(
        mutations
            .iter()
            .any(|m| matches!(m, Mutation::CreateText { text, .. } if text == "alive")),
        "healthy sibling text missing despite a panicking neighbour: {mutations:#?}",
    );
}
