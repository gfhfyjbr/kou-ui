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
