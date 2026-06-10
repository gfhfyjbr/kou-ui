//! Runtime re-entrancy and panic-recovery regressions:
//! * a setter called from inside another setter's `update` closure must not
//!   panic with a `BorrowMutError`;
//! * a component that panics on a *re*-render keeps its previous output and
//!   recovers on the next successful render (including the hook-count
//!   bookkeeping when the panic happens between hook calls).

use std::cell::RefCell;
use std::rc::Rc;

use kou_core::{Element, NoOpRenderer, Reconciler, component, div, text};
use kou_hooks::{Setter, use_state};
use kou_renderer::Mutation;

type SetterStore<T> = Rc<RefCell<Option<Setter<T>>>>;

#[test]
fn setter_inside_setter_update_does_not_panic() {
    let set_a: SetterStore<u32> = Rc::new(RefCell::new(None));
    let set_b: SetterStore<u32> = Rc::new(RefCell::new(None));
    let observed: Rc<RefCell<(u32, u32)>> = Rc::new(RefCell::new((0, 0)));

    let app = {
        let set_a = set_a.clone();
        let set_b = set_b.clone();
        let observed = observed.clone();
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            let (a, setter_a) = use_state(|| 0u32);
            let (b, setter_b) = use_state(|| 0u32);
            *set_a.borrow_mut() = Some(setter_a);
            *set_b.borrow_mut() = Some(setter_b);
            *observed.borrow_mut() = (*a, *b);
            text(format!("{a}/{b}"))
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));

    // Derive `b` from `a` inside the update closure — the natural
    // "dependent state" pattern that used to hit a BorrowMutError.
    let b = set_b.borrow().clone().expect("setter b");
    set_a
        .borrow()
        .as_ref()
        .expect("setter a")
        .update(move |a| {
            *a += 1;
            b.set(42);
        });
    reconciler.tick();

    assert_eq!(
        *observed.borrow(),
        (1, 42),
        "both the outer and the nested update must be applied",
    );
}

#[test]
fn rerender_panic_keeps_previous_output_and_recovers() {
    let set_n: SetterStore<u32> = Rc::new(RefCell::new(None));

    let app = {
        let set_n = set_n.clone();
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            // First hook.
            let (n, setter) = use_state(|| 0u32);
            *set_n.borrow_mut() = Some(setter);
            let n = *n;
            // Panic *between* hook calls on n == 1 — exercises the aborted
            // hook-count path (a partial count must not poison the tape).
            if n == 1 {
                panic!("transient render failure");
            }
            // Second hook.
            let (_other, _s) = use_state(|| 0u8);
            div().child(text(format!("value {n}"))).build()
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));

    reconciler.mount(component(app));
    let _ = reconciler.renderer_mut().take_mutations();

    // Trigger the panicking render.
    set_n.borrow().as_ref().unwrap().set(1);
    reconciler.tick();
    let during_panic = reconciler.renderer_mut().take_mutations();
    assert!(
        !during_panic
            .iter()
            .any(|m| matches!(m, Mutation::RemoveNode { .. })),
        "a re-render panic must keep the previous output, not unmount it: {during_panic:#?}",
    );

    // Next render succeeds and updates in place.
    set_n.borrow().as_ref().unwrap().set(2);
    reconciler.tick();
    std::panic::set_hook(previous_hook);

    let after_recovery = reconciler.renderer_mut().take_mutations();
    assert!(
        after_recovery
            .iter()
            .any(|m| matches!(m, Mutation::SetText { text, .. } if text == "value 2")),
        "the component must recover with its state intact: {after_recovery:#?}",
    );
}
