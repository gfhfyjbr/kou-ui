//! `FiberFlags` accounting during render and update.
//!
//! Verifies that the diff path tags fibers with the right effect flag and
//! propagates `SUBTREE_DIRTY` up to the root, so a future Phase-3 commit
//! walker can skip clean subtrees.

use std::cell::RefCell;
use std::rc::Rc;

use kou_core::{Element, FiberFlags, FiberKind, NoOpRenderer, Reconciler, component, div, text};
use kou_hooks::{Setter, use_state};

/// Walk every fiber in the arena and collect `(kind discriminant, flags)`.
fn fiber_flag_summary(reconciler: &Reconciler<NoOpRenderer>) -> Vec<(&'static str, FiberFlags)> {
    let mut summary = Vec::new();
    let Some(root) = reconciler.root else {
        return summary;
    };
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let fiber = &reconciler.arena[id];
        let label = match &fiber.kind {
            FiberKind::Host { .. } => "Host",
            FiberKind::Text { .. } => "Text",
            FiberKind::Component { .. } => "Component",
            FiberKind::Fragment => "Fragment",
            FiberKind::Context { .. } => "Context",
        };
        summary.push((label, fiber.flags));
        for child in reconciler.arena.children(id) {
            stack.push(child);
        }
    }
    summary
}

#[test]
fn fresh_mount_sets_placement_flags() {
    fn app() -> Element {
        div().child(text("hello")).build()
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));

    let summary = fiber_flag_summary(&reconciler);

    // Every Host / Text fiber must be flagged PLACEMENT.
    for (label, flags) in &summary {
        if *label == "Host" || *label == "Text" {
            assert!(
                flags.contains(FiberFlags::PLACEMENT),
                "{label} fiber missing PLACEMENT flag (flags={flags:?})",
            );
        }
    }
    // The component fiber must carry SUBTREE_DIRTY (placements bubbled up).
    let component_flags = summary
        .iter()
        .find_map(|(label, flags)| (*label == "Component").then_some(*flags))
        .expect("component fiber present");
    assert!(
        component_flags.contains(FiberFlags::SUBTREE_DIRTY),
        "component fiber missing SUBTREE_DIRTY (flags={component_flags:?})",
    );
}

#[test]
fn text_update_sets_update_flag_and_bubbles() {
    struct Driver {
        setter: Rc<RefCell<Option<Setter<i32>>>>,
    }
    let driver = Driver {
        setter: Rc::new(RefCell::new(None)),
    };
    let setter_store = driver.setter.clone();

    let app = {
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            let (count, setter) = use_state(|| 0i32);
            *setter_store.borrow_mut() = Some(setter.clone());
            div().child(text(format!("count={}", *count))).build()
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));

    if let Some(setter) = driver.setter.borrow().as_ref() {
        setter.update(|count| *count = 7);
    }
    reconciler.tick();

    let summary = fiber_flag_summary(&reconciler);
    let text_flags = summary
        .iter()
        .find_map(|(label, flags)| (*label == "Text").then_some(*flags))
        .expect("text fiber present");
    assert!(
        text_flags.contains(FiberFlags::UPDATE),
        "text fiber missing UPDATE flag (flags={text_flags:?})",
    );

    // The text's parent host should at least be SUBTREE_DIRTY.
    let host_flags = summary
        .iter()
        .find_map(|(label, flags)| (*label == "Host").then_some(*flags))
        .expect("host fiber present");
    assert!(
        host_flags.contains(FiberFlags::SUBTREE_DIRTY),
        "host fiber missing SUBTREE_DIRTY (flags={host_flags:?})",
    );
}
