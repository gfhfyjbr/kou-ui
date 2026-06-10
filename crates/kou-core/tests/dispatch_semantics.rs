//! Event-dispatch semantics: `once` / `capture` listener options,
//! per-kind bubbling (enter/leave, focus/blur), and `current_target`
//! retargeting during the walk.

use std::cell::RefCell;
use std::rc::Rc;

use kou_core::{Element, NoOpRenderer, Reconciler, button, component, div, text};
use kou_events::{
    ClickEvent, DomEvent, EventKind, Modifiers, MouseButton, PointerEvent, PointerKind,
};
use kou_renderer::{HostId, ListenerOptions, Mutation};

/// Mount `app`, drain the mount transcript, and return the host id that has
/// a listener of `kind` attached (first match in mount order).
fn mount_and_find_listener(
    reconciler: &mut Reconciler<NoOpRenderer>,
    app: impl Fn() -> Element + Copy + 'static,
    kind: EventKind,
) -> HostId {
    reconciler.mount(component(app));
    reconciler
        .renderer_mut()
        .take_mutations()
        .iter()
        .find_map(|m| match m {
            Mutation::AttachListener { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
        .expect("expected a listener of the requested kind")
}

fn click(target: HostId) -> DomEvent<HostId> {
    DomEvent::Click(ClickEvent::new(target, MouseButton::Left, Modifiers::empty()))
}

#[test]
fn once_listener_fires_exactly_once_and_detaches() {
    let count = Rc::new(RefCell::new(0u32));
    let app = {
        let count = count.clone();
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            let count = count.clone();
            button()
                .on_once(EventKind::Click, move |_| *count.borrow_mut() += 1)
                .child(text("hit me"))
                .build()
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let target = mount_and_find_listener(&mut reconciler, app, EventKind::Click);

    reconciler.renderer_mut().push_event(click(target));
    reconciler.tick();
    reconciler.renderer_mut().push_event(click(target));
    reconciler.tick();

    assert_eq!(*count.borrow(), 1, "`once` listener must fire exactly once");
    // The kind had a single listener — it must have been detached.
    let mutations = reconciler.renderer_mut().take_mutations();
    assert!(
        mutations.iter().any(|m| matches!(
            m,
            Mutation::DetachListener { kind: EventKind::Click, .. }
        )),
        "expected DetachListener after the once-listener fired: {mutations:#?}",
    );
}

#[test]
fn capture_listener_runs_before_target() {
    let order: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
    let app = {
        let order_outer = order.clone();
        let order_inner = order.clone();
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            let order_outer = order_outer.clone();
            let order_inner = order_inner.clone();
            div()
                .on_capture(EventKind::Click, move |_| {
                    order_outer.borrow_mut().push("ancestor-capture")
                })
                .child(
                    button()
                        .on(
                            EventKind::Click,
                            Rc::new(move |_: &DomEvent<HostId>| {
                                order_inner.borrow_mut().push("target")
                            }),
                        )
                        .child(text("hit me")),
                )
                .build()
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    // The button (target) is the host with the *non-capture* click listener.
    let target = reconciler
        .renderer_mut()
        .take_mutations()
        .iter()
        .find_map(|m| match m {
            Mutation::AttachListener {
                id,
                kind: EventKind::Click,
                options,
            } if !options.capture => Some(*id),
            _ => None,
        })
        .expect("button click listener");

    reconciler.renderer_mut().push_event(click(target));
    reconciler.tick();

    assert_eq!(
        *order.borrow(),
        ["ancestor-capture", "target"],
        "capture listeners on ancestors run before the target's listeners",
    );
}

#[test]
fn pointer_enter_does_not_bubble() {
    let parent_saw: Rc<RefCell<u32>> = Rc::new(RefCell::new(0));
    let app = {
        let parent_saw = parent_saw.clone();
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            let parent_saw = parent_saw.clone();
            div()
                .on_with(EventKind::PointerEnter, ListenerOptions::default(), move |_| {
                    *parent_saw.borrow_mut() += 1
                })
                .child(button().child(text("inner")))
                .build()
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let parent = mount_and_find_listener(&mut reconciler, app, EventKind::PointerEnter);

    // Enter dispatched *at the parent itself* must fire its listener…
    reconciler
        .renderer_mut()
        .push_event(DomEvent::Pointer(PointerEvent::new_minimal(
            PointerKind::Enter,
            parent,
            (0.0, 0.0),
            MouseButton::Left,
            Modifiers::empty(),
        )));
    reconciler.tick();
    assert_eq!(*parent_saw.borrow(), 1, "target-phase delivery still works");

    // …but Enter targeted at the child must NOT bubble up to the parent.
    // The child button is the only other host: find it in the arena.
    let child = {
        let root = reconciler.root.expect("mounted");
        let mut found = None;
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if let Some(host) = reconciler.arena[id].host_id
                && host != parent
            {
                found = Some(host);
            }
            for c in reconciler.arena.children(id) {
                stack.push(c);
            }
        }
        found.expect("child host")
    };
    reconciler
        .renderer_mut()
        .push_event(DomEvent::Pointer(PointerEvent::new_minimal(
            PointerKind::Enter,
            child,
            (0.0, 0.0),
            MouseButton::Left,
            Modifiers::empty(),
        )));
    reconciler.tick();
    assert_eq!(
        *parent_saw.borrow(),
        1,
        "pointerenter on a child must not bubble to the parent",
    );
}

#[test]
fn current_target_points_at_listening_node_while_bubbling() {
    let seen: Rc<RefCell<Vec<(HostId, HostId)>>> = Rc::new(RefCell::new(Vec::new()));
    let app = {
        let seen = seen.clone();
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            let seen = seen.clone();
            div()
                .on_with(EventKind::Click, ListenerOptions::default(), move |event| {
                    seen.borrow_mut()
                        .push((event.target(), event.current_target()));
                })
                .child(button().child(text("inner")))
                .build()
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let parent = mount_and_find_listener(&mut reconciler, app, EventKind::Click);
    // Find the child button host.
    let child = {
        let root = reconciler.root.expect("mounted");
        let mut found = None;
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if let Some(host) = reconciler.arena[id].host_id
                && host != parent
            {
                found = Some(host);
            }
            for c in reconciler.arena.children(id) {
                stack.push(c);
            }
        }
        found.expect("child host")
    };

    reconciler.renderer_mut().push_event(click(child));
    reconciler.tick();

    let seen = seen.borrow();
    assert_eq!(seen.len(), 1);
    let (target, current) = seen[0];
    assert_eq!(target, child, "target stays the dispatch origin");
    assert_eq!(
        current, parent,
        "current_target must point at the node whose listener is running",
    );
}
