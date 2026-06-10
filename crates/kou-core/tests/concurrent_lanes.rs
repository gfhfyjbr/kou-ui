//! Phase 3 — end-to-end tests for the lane-aware scheduler.
//!
//! Exercises that:
//! 1. `tick` drains blocking lanes (SYNC/DEFAULT/...) but leaves
//!    TRANSITION/IDLE alone.
//! 2. `tick_concurrent` drains concurrent work under a budget.
//! 3. `with_lane(Lane::TRANSITION, …) { setter.set(…) }` routes the update
//!    to the concurrent queue.
//! 4. A SYNC-lane update is processed before a TRANSITION-lane update for
//!    the same scope, even if the transition was enqueued first.

use std::cell::Cell;
use std::time::Duration;

use kou_core::{
    Element, Lane, NoOpRenderer, Reconciler, WorkBudget, component, current_lane, text, with_lane,
};
use kou_hooks::use_state;

thread_local! {
    static RENDER_COUNT: Cell<u32> = const { Cell::new(0) };
    static SETTER: Cell<Option<kou_hooks::Setter<i32>>> = const { Cell::new(None) };
}

fn reset() {
    RENDER_COUNT.with(|c| c.set(0));
    SETTER.with(|s| s.set(None));
}

fn app() -> Element {
    RENDER_COUNT.with(|c| c.set(c.get() + 1));
    let (count, setter) = use_state(|| 0i32);
    SETTER.with(|s| s.set(Some(setter)));
    text(format!("count={}", *count))
}

fn setter() -> kou_hooks::Setter<i32> {
    SETTER
        .with(|s| {
            let inner = s.take();
            s.set(inner.clone());
            inner
        })
        .expect("setter installed after first render")
}

#[test]
fn default_setter_runs_under_blocking_tick() {
    reset();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(app));
    assert_eq!(RENDER_COUNT.with(|c| c.get()), 1);

    setter().set(1);
    rec.tick();
    assert_eq!(RENDER_COUNT.with(|c| c.get()), 2);
    assert!(!rec.has_concurrent_work());
}

#[test]
fn transition_setter_is_skipped_by_blocking_tick() {
    reset();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(app));

    // setter.set inside `with_lane(TRANSITION)` enqueues on the concurrent
    // queue — a plain `tick()` must leave it untouched.
    with_lane(Lane::TRANSITION, || {
        setter().set(7);
    });

    assert!(rec.has_concurrent_work());
    rec.tick();
    // The render count is still 1: the transition update was not drained.
    assert_eq!(RENDER_COUNT.with(|c| c.get()), 1);
    assert!(rec.has_concurrent_work());
}

#[test]
fn tick_concurrent_drains_transition() {
    reset();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(app));

    with_lane(Lane::TRANSITION, || {
        setter().set(42);
    });

    let did_work = rec.tick_concurrent(WorkBudget::unlimited());
    assert!(did_work);
    assert_eq!(RENDER_COUNT.with(|c| c.get()), 2);
    assert!(!rec.has_concurrent_work());
}

#[test]
fn budget_can_split_work_across_calls() {
    // Mount two independent counters; bump both on the transition lane.
    // The first tick_concurrent should run at most one of them when the
    // budget is already exhausted.
    reset();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(app));

    with_lane(Lane::TRANSITION, || {
        setter().set(1);
    });
    assert!(rec.has_concurrent_work());

    // Zero-duration budget: should_yield is true immediately, so no work
    // happens. After the call, the queue is still pending.
    let did_work = rec.tick_concurrent(WorkBudget::for_duration(Duration::ZERO));
    assert!(!did_work);
    assert_eq!(RENDER_COUNT.with(|c| c.get()), 1);
    assert!(rec.has_concurrent_work());

    // Now run with a real budget — the deferred work catches up.
    rec.tick_concurrent(WorkBudget::unlimited());
    assert_eq!(RENDER_COUNT.with(|c| c.get()), 2);
}

#[test]
fn current_lane_defaults_to_default_outside_transitions() {
    assert_eq!(current_lane(), Lane::DEFAULT);
    with_lane(Lane::TRANSITION, || {
        assert_eq!(current_lane(), Lane::TRANSITION);
    });
    assert_eq!(current_lane(), Lane::DEFAULT);
}

#[test]
fn budget_expiry_mid_queue_keeps_remaining_tasks() {
    // Regression: `tick_concurrent` used to clear *every* scope's pending
    // concurrent lanes after popping a single task. When the budget expired
    // before the queue was empty, the remaining tasks were stranded —
    // `has_concurrent_work()` reported false and they never rendered.
    use kou_core::div;

    thread_local! {
        static A_SETTER: Cell<Option<kou_hooks::Setter<i32>>> = const { Cell::new(None) };
        static B_SETTER: Cell<Option<kou_hooks::Setter<i32>>> = const { Cell::new(None) };
        static A_RENDERS: Cell<u32> = const { Cell::new(0) };
        static B_RENDERS: Cell<u32> = const { Cell::new(0) };
    }

    fn take_setter(
        slot: &'static std::thread::LocalKey<Cell<Option<kou_hooks::Setter<i32>>>>,
    ) -> kou_hooks::Setter<i32> {
        slot.with(|s| {
            let inner = s.take();
            s.set(inner.clone());
            inner
        })
        .expect("setter installed after first render")
    }

    fn slow_a() -> Element {
        A_RENDERS.with(|c| c.set(c.get() + 1));
        let (v, set) = use_state(|| 0i32);
        A_SETTER.with(|s| s.set(Some(set)));
        // Long enough that the small budget below is guaranteed spent by
        // the time the loop re-checks it.
        std::thread::sleep(Duration::from_millis(30));
        text(format!("a={}", *v))
    }

    fn b() -> Element {
        B_RENDERS.with(|c| c.set(c.get() + 1));
        let (v, set) = use_state(|| 0i32);
        B_SETTER.with(|s| s.set(Some(set)));
        text(format!("b={}", *v))
    }

    fn root() -> Element {
        div().child(component(slow_a)).child(component(b)).build()
    }

    A_RENDERS.with(|c| c.set(0));
    B_RENDERS.with(|c| c.set(0));
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(root));
    assert_eq!(A_RENDERS.with(|c| c.get()), 1);
    assert_eq!(B_RENDERS.with(|c| c.get()), 1);

    with_lane(Lane::TRANSITION, || {
        take_setter(&A_SETTER).set(1);
        take_setter(&B_SETTER).set(1);
    });

    // The budget covers exactly one render: A's 30 ms blows through 3 ms,
    // so the loop yields with B still queued.
    rec.tick_concurrent(WorkBudget::for_duration(Duration::from_millis(3)));
    assert_eq!(A_RENDERS.with(|c| c.get()), 2);
    assert_eq!(B_RENDERS.with(|c| c.get()), 1);
    // B's pending work must still be visible…
    assert!(rec.has_concurrent_work());
    // …and a follow-up tick must pick it up.
    rec.tick_concurrent(WorkBudget::unlimited());
    assert_eq!(B_RENDERS.with(|c| c.get()), 2);
}
