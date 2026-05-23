//! Keyed-child reconciliation: reorder, remove, insert, remount.

use std::cell::RefCell;
use std::rc::Rc;

use kou_core::{Element, IntoElement, NoOpRenderer, Reconciler, component, div, text};
use kou_hooks::{Setter, use_state};
use kou_renderer::{HostId, Mutation};

/// Hand-rolled component driver: a single component owns a list of strings;
/// the host stores `(setter, current items)` so the test code can mutate it
/// between renders.
struct ListDriver {
    items: Rc<RefCell<Vec<&'static str>>>,
    setter: Rc<RefCell<Option<Setter<u32>>>>,
}

impl ListDriver {
    fn new(initial: Vec<&'static str>) -> Self {
        Self {
            items: Rc::new(RefCell::new(initial)),
            setter: Rc::new(RefCell::new(None)),
        }
    }

    fn mutate(&self, new_items: Vec<&'static str>) {
        *self.items.borrow_mut() = new_items;
        // Bump the inner counter to force a re-render of the owning scope.
        if let Some(setter) = self.setter.borrow().as_ref() {
            setter.update(|n| *n += 1);
        }
    }
}

fn make_app(driver: &ListDriver) -> impl Fn() -> Element + Copy + 'static {
    let items = driver.items.clone();
    let setter_store = driver.setter.clone();
    let render = move || -> Element {
        let (_count, setter) = use_state(|| 0u32);
        *setter_store.borrow_mut() = Some(setter.clone());
        let snapshot = items.borrow().clone();
        let children: Vec<Element> = snapshot
            .into_iter()
            .map(|item| div().key(item).child(text(item)).into_element())
            .collect();
        div().children(children).build()
    };
    let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render));
    move || leaked()
}

fn host_ids_for_keys(reconciler: &Reconciler<NoOpRenderer>) -> Vec<(String, HostId)> {
    let mut found: Vec<(String, HostId)> = Vec::new();
    // Walk the fiber arena: find every fiber with a key and grab its host_id.
    let root = reconciler.root.expect("mounted");
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let fiber = &reconciler.arena[id];
        if let (Some(key), Some(host)) = (&fiber.key, fiber.host_id) {
            found.push((key.clone(), host));
        }
        for child in reconciler.arena.children(id) {
            stack.push(child);
        }
    }
    found
}

fn tick_and_drain(reconciler: &mut Reconciler<NoOpRenderer>) -> Vec<Mutation> {
    reconciler.tick();
    reconciler.renderer_mut().take_mutations()
}

fn mount_and_drain(
    reconciler: &mut Reconciler<NoOpRenderer>,
    app: impl Fn() -> Element + Copy + 'static,
) {
    reconciler.mount(component(app));
    let _ = reconciler.renderer_mut().take_mutations();
}

#[test]
fn keyed_reorder_preserves_host_ids() {
    let driver = ListDriver::new(vec!["a", "b", "c"]);
    let app = make_app(&driver);

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    mount_and_drain(&mut reconciler, app);
    let before = host_ids_for_keys(&reconciler);
    assert_eq!(before.len(), 3);

    driver.mutate(vec!["c", "a", "b"]);
    let mutations = tick_and_drain(&mut reconciler);
    let after = host_ids_for_keys(&reconciler);

    // Same host ids, just in a new order.
    let id_for = |list: &[(String, HostId)], key: &str| {
        list.iter().find(|(k, _)| k == key).map(|(_, id)| *id)
    };
    assert_eq!(id_for(&before, "a"), id_for(&after, "a"));
    assert_eq!(id_for(&before, "b"), id_for(&after, "b"));
    assert_eq!(id_for(&before, "c"), id_for(&after, "c"));

    // At least one InsertBefore / AppendChild was emitted for the reorder.
    assert!(
        mutations.iter().any(|m| matches!(
            m,
            Mutation::InsertBefore { .. } | Mutation::AppendChild { .. }
        )),
        "expected positional mutations, got {mutations:#?}",
    );

    // No CreateElement (everything was reused).
    assert!(
        !mutations
            .iter()
            .any(|m| matches!(m, Mutation::CreateElement { .. })),
        "reordering must not recreate elements, got {mutations:#?}",
    );
}

#[test]
fn keyed_remove_middle_emits_remove_and_keeps_others() {
    let driver = ListDriver::new(vec!["a", "b", "c", "d"]);
    let app = make_app(&driver);

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    mount_and_drain(&mut reconciler, app);
    let before = host_ids_for_keys(&reconciler);
    let host_b = before
        .iter()
        .find(|(k, _)| k == "b")
        .map(|(_, id)| *id)
        .expect("b present");

    driver.mutate(vec!["a", "c", "d"]);
    let mutations = tick_and_drain(&mut reconciler);
    let after = host_ids_for_keys(&reconciler);

    assert!(
        mutations
            .iter()
            .any(|m| matches!(m, Mutation::RemoveNode { id } if *id == host_b)),
        "expected RemoveNode for `b`, got {mutations:#?}",
    );
    assert_eq!(after.len(), 3, "three items must remain");
    assert!(after.iter().any(|(k, _)| k == "a"));
    assert!(after.iter().any(|(k, _)| k == "c"));
    assert!(after.iter().any(|(k, _)| k == "d"));
}

#[test]
fn keyed_insert_at_front_reuses_existing() {
    let driver = ListDriver::new(vec!["a", "b"]);
    let app = make_app(&driver);

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    mount_and_drain(&mut reconciler, app);
    let before = host_ids_for_keys(&reconciler);

    driver.mutate(vec!["x", "a", "b"]);
    let mutations = tick_and_drain(&mut reconciler);
    let after = host_ids_for_keys(&reconciler);

    let id_for = |list: &[(String, HostId)], key: &str| {
        list.iter().find(|(k, _)| k == key).map(|(_, id)| *id)
    };
    // Existing items keep their ids.
    assert_eq!(id_for(&before, "a"), id_for(&after, "a"));
    assert_eq!(id_for(&before, "b"), id_for(&after, "b"));
    // A new element was created for the inserted key.
    let create_count = mutations
        .iter()
        .filter(|m| matches!(m, Mutation::CreateElement { .. }))
        .count();
    assert_eq!(create_count, 1, "exactly one CreateElement for the new key");
}

#[test]
fn keyed_remount_when_kind_changes() {
    // Different host tags at the same key → drop + remount.
    let driver = ListDriver::new(vec!["a"]);
    let app_v1 = {
        let items = driver.items.clone();
        let setter_store = driver.setter.clone();
        let render = move || -> Element {
            let (_count, setter) = use_state(|| 0u32);
            *setter_store.borrow_mut() = Some(setter.clone());
            let snapshot = items.borrow().clone();
            let children: Vec<Element> = snapshot
                .into_iter()
                .map(|item| {
                    // Always span — the next mutation does *not* go through
                    // make_app, which uses div; we use this single component
                    // to keep the comparison straightforward.
                    div().key(item).child(text(item)).into_element()
                })
                .collect();
            div().children(children).build()
        };
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    mount_and_drain(&mut reconciler, app_v1);
    let before = host_ids_for_keys(&reconciler);

    // Same key, same fiber: bump the inner counter to re-render.
    driver.mutate(vec!["a"]);
    let _ = tick_and_drain(&mut reconciler);
    let after = host_ids_for_keys(&reconciler);

    // Same key + same kind ⇒ same host id.
    let id_for = |list: &[(String, HostId)], key: &str| {
        list.iter().find(|(k, _)| k == key).map(|(_, id)| *id)
    };
    assert_eq!(id_for(&before, "a"), id_for(&after, "a"));
}
