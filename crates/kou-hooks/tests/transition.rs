//! Phase 3 — end-to-end tests for `use_transition` and `use_deferred_value`.

use std::cell::Cell;

use kou_core::{
    Element, NoOpRenderer, Reconciler, SchedulerCallback, SchedulerRuntime, WorkBudget, component,
    text,
};
use kou_hooks::{
    Setter, StartTransition, use_animation_frame_when, use_deferred_value, use_state,
    use_transition,
};

thread_local! {
    static RENDER_COUNT: Cell<u32> = const { Cell::new(0) };
    static IS_PENDING: Cell<bool> = const { Cell::new(false) };
    static START: Cell<Option<StartTransition>> = const { Cell::new(None) };
    static SET_VALUE: Cell<Option<Setter<i32>>> = const { Cell::new(None) };
    static LAST_DEFERRED: Cell<i32> = const { Cell::new(-1) };
}

fn reset() {
    RENDER_COUNT.with(|c| c.set(0));
    IS_PENDING.with(|c| c.set(false));
    START.with(|c| c.set(None));
    SET_VALUE.with(|c| c.set(None));
    LAST_DEFERRED.with(|c| c.set(-1));
}

// ── use_transition ────────────────────────────────────────────────────────

fn transition_app() -> Element {
    RENDER_COUNT.with(|c| c.set(c.get() + 1));
    let (value, setter) = use_state(|| 0i32);
    let (pending, start) = use_transition();
    IS_PENDING.with(|c| c.set(pending));
    START.with(|c| c.set(Some(start)));
    SET_VALUE.with(|c| c.set(Some(setter)));
    text(format!("v={}", *value))
}

#[test]
fn use_transition_flips_pending_around_concurrent_drain() {
    reset();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(transition_app));

    assert!(!IS_PENDING.with(|c| c.get()));
    assert_eq!(RENDER_COUNT.with(|c| c.get()), 1);

    let start = START
        .with(|c| {
            let v = c.take();
            c.set(v.clone());
            v
        })
        .unwrap();
    let setter = SET_VALUE
        .with(|c| {
            let v = c.take();
            c.set(v.clone());
            v
        })
        .unwrap();

    // Fire start.run with a transition-lane setter. The "pending=true" flip
    // happens on the sync lane, so the next `tick` shows pending=true even
    // before the transition has been drained.
    start.run(move || {
        setter.set(99);
    });

    rec.tick(); // drain blocking (pending=true flip + ...)
    assert!(IS_PENDING.with(|c| c.get()));
    assert!(rec.has_concurrent_work());

    rec.tick_concurrent(WorkBudget::unlimited());
    // Concurrent drained: value=99 committed + pending toggled back off
    // also via the transition lane. Now one more sync tick is needed to
    // re-render with the new pending value, because the transition-lane
    // flip itself enqueues a SYNC-equivalent state read. We just verify
    // the value caught up.
    rec.tick();
    assert!(!IS_PENDING.with(|c| c.get()));
}

/// Regression: a panic inside the transition body must not leave
/// `is_pending` stuck at `true` — the off-flip is enqueued by a drop guard
/// that runs even on unwind.
#[test]
fn use_transition_recovers_when_body_panics() {
    reset();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(transition_app));

    let start = START
        .with(|c| {
            let v = c.take();
            c.set(v.clone());
            v
        })
        .unwrap();

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        start.run(|| panic!("boom in transition body"));
    }));
    assert!(result.is_err(), "the body's panic must propagate");

    // The sync "pending=true" flip still lands…
    rec.tick();
    assert!(IS_PENDING.with(|c| c.get()));

    // …and the transition-lane off-flip was enqueued despite the unwind,
    // so draining the concurrent lane releases the pending state.
    rec.tick_concurrent(WorkBudget::unlimited());
    rec.tick();
    assert!(
        !IS_PENDING.with(|c| c.get()),
        "is_pending must flip back off even when the body panicked"
    );
}

// ── use_deferred_value ────────────────────────────────────────────────────

fn deferred_app() -> Element {
    RENDER_COUNT.with(|c| c.set(c.get() + 1));
    let (value, setter) = use_state(|| 0i32);
    let deferred = use_deferred_value(*value);
    LAST_DEFERRED.with(|c| c.set(deferred));
    SET_VALUE.with(|c| c.set(Some(setter)));
    text(format!("v={value} deferred={deferred}"))
}

#[test]
fn use_deferred_value_lags_one_transition_behind() {
    reset();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(deferred_app));

    assert_eq!(RENDER_COUNT.with(|c| c.get()), 1);
    assert_eq!(LAST_DEFERRED.with(|c| c.get()), 0);

    let setter = SET_VALUE
        .with(|c| {
            let v = c.take();
            c.set(v.clone());
            v
        })
        .unwrap();

    // Bump the live value on the DEFAULT lane: blocking re-render shows
    // the new value=1 but deferred still reads 0 because the catch-up was
    // queued on the TRANSITION lane.
    setter.set(1);
    rec.tick();
    assert_eq!(LAST_DEFERRED.with(|c| c.get()), 0);
    assert!(rec.has_concurrent_work());

    // Drain the concurrent lane: deferred catches up, the component is
    // re-rendered under TRANSITION and now reports the new deferred value.
    rec.tick_concurrent(WorkBudget::unlimited());
    assert_eq!(LAST_DEFERRED.with(|c| c.get()), 1);
}

// ── use_animation_frame_when ──────────────────────────────────────────────

/// In-process queue acting as a stand-in for the TUI loop's wake-up adapter.
/// `drain()` returns the callbacks the hook posted so the test can run them
/// manually between ticks.
#[derive(Clone, Default)]
struct TestHostRuntime {
    pending: std::rc::Rc<std::cell::RefCell<Vec<SchedulerCallback>>>,
}

impl TestHostRuntime {
    fn drain(&self) -> Vec<SchedulerCallback> {
        std::mem::take(&mut *self.pending.borrow_mut())
    }
}

impl SchedulerRuntime for TestHostRuntime {
    fn request_callback(&self, callback: SchedulerCallback) {
        self.pending.borrow_mut().push(callback);
    }
}

thread_local! {
    static ANIM_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static ANIM_FRAMES: Cell<u32> = const { Cell::new(0) };
    static ANIM_LAST_ELAPSED: Cell<f64> = const { Cell::new(0.0) };
    static ANIM_TICK_SETTER: Cell<Option<Setter<u32>>> = const { Cell::new(None) };
}

fn anim_app() -> Element {
    // `frames_done` is a dummy state — every callback bumps it. That
    // dirties the scope so the next tick re-renders and the hook re-arms.
    let (frames_done, setter) = use_state(|| 0u32);
    ANIM_TICK_SETTER.with(|c| c.set(Some(setter.clone())));

    let active = ANIM_ACTIVE.with(|c| c.get());
    let setter_for_cb = setter.clone();
    use_animation_frame_when(active, move |elapsed_ms| {
        ANIM_FRAMES.with(|c| c.set(c.get() + 1));
        ANIM_LAST_ELAPSED.with(|c| c.set(elapsed_ms));
        // Bump our own state so the hook's owning component re-renders
        // on the next tick — that's where it re-arms the frame request.
        let setter = setter_for_cb.clone();
        setter.update(|n| *n += 1);
    });

    text(format!("frames_done={frames_done}"))
}

/// Spin the host-callback / tick loop until either `max_iterations` is
/// exhausted or the queue is empty *and* a fresh tick produced no new
/// callbacks. Mirrors `launch_with_options`'s "tick → drain → tick"
/// rhythm, just with manual iteration so the test can assert on the
/// final state.
fn pump(rec: &mut Reconciler<NoOpRenderer>, host: &TestHostRuntime, max_iterations: usize) {
    for _ in 0..max_iterations {
        rec.tick();
        let callbacks = host.drain();
        if callbacks.is_empty() {
            return;
        }
        for cb in callbacks {
            cb();
        }
    }
}

#[test]
fn animation_frame_loop_runs_until_active_flips_off() {
    ANIM_ACTIVE.with(|c| c.set(false));
    ANIM_FRAMES.with(|c| c.set(0));
    ANIM_LAST_ELAPSED.with(|c| c.set(0.0));
    ANIM_TICK_SETTER.with(|c| c.set(None));

    let host = TestHostRuntime::default();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.runtime().set_host_runtime(Box::new(host.clone()));
    rec.mount(component(anim_app));

    // Initial render with `active=false`: no callbacks requested.
    assert!(host.drain().is_empty());
    assert_eq!(ANIM_FRAMES.with(|c| c.get()), 0);

    // Helper to mark the app's scope dirty without changing any user-
    // visible state (mirrors how a real `setter.set` from a button
    // handler would trigger a re-render).
    let bump = || {
        let setter = ANIM_TICK_SETTER
            .with(|c| {
                let v = c.take();
                c.set(v.clone());
                v
            })
            .unwrap();
        setter.update(|n| *n += 1);
    };

    // Flip the animation on, then pump a handful of frames. The frame
    // counter must advance and elapsed time must be non-negative.
    ANIM_ACTIVE.with(|c| c.set(true));
    bump();
    rec.tick();
    let mut frames = 0u32;
    for _ in 0..5 {
        let pending = host.drain();
        if pending.is_empty() {
            break;
        }
        for cb in pending {
            cb();
        }
        frames += 1;
        rec.tick();
    }
    assert!(frames >= 3, "expected ≥3 frames, got {frames}");
    assert_eq!(ANIM_FRAMES.with(|c| c.get()), frames);
    assert!(ANIM_LAST_ELAPSED.with(|c| c.get()) >= 0.0);

    // Switch the animation off. Pump until the host queue settles, then
    // confirm that no further frames are scheduled — the loop unwinds
    // cleanly.
    ANIM_ACTIVE.with(|c| c.set(false));
    bump();
    pump(&mut rec, &host, 8);
    assert!(
        host.drain().is_empty(),
        "no new frame should be armed once active=false"
    );
}

/// Regression test for "animation stuck after rapid toggle".
///
/// Scenario: the previous animation just finished (`active=false`) but
/// its last frame callback is still parked in the host queue. The user
/// immediately toggles the animation back on. Before the fix, the hook
/// would refuse to arm a fresh callback because the stale one looked
/// "scheduled"; the stale callback then bailed out on the version
/// check, leaving no frame in flight and the animation frozen.
///
/// After the fix, every render arms an independent callback gated by
/// version, so the stale one no-ops and the fresh one drives the
/// animation forward.
#[test]
fn rapid_active_toggle_does_not_strand_animation() {
    ANIM_ACTIVE.with(|c| c.set(false));
    ANIM_FRAMES.with(|c| c.set(0));
    ANIM_LAST_ELAPSED.with(|c| c.set(0.0));
    ANIM_TICK_SETTER.with(|c| c.set(None));

    let host = TestHostRuntime::default();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.runtime().set_host_runtime(Box::new(host.clone()));
    rec.mount(component(anim_app));

    let bump = || {
        let setter = ANIM_TICK_SETTER
            .with(|c| {
                let v = c.take();
                c.set(v.clone());
                v
            })
            .unwrap();
        setter.update(|n| *n += 1);
    };

    // Arm a frame, then flip active off mid-flight without draining.
    ANIM_ACTIVE.with(|c| c.set(true));
    bump();
    rec.tick();
    // Drain whatever was armed; immediately re-fill by leaving a stale
    // callback in queue.
    let _ = host.drain();

    // Re-arm so we have a parked stale callback (active was true).
    bump();
    rec.tick();
    assert!(!host.pending.borrow().is_empty(), "callback must be parked");

    // Flip off — but don't drain. Now flip back on. This is the
    // pattern that stalled the previous implementation.
    ANIM_ACTIVE.with(|c| c.set(false));
    bump();
    rec.tick();
    ANIM_ACTIVE.with(|c| c.set(true));
    bump();
    rec.tick();

    // Pump the queue: at least one callback must run to actual effect
    // (frame counter > 0 after the toggle dance).
    let frames_before = ANIM_FRAMES.with(|c| c.get());
    pump(&mut rec, &host, 8);
    let frames_after = ANIM_FRAMES.with(|c| c.get());
    assert!(
        frames_after > frames_before,
        "animation must continue running after a rapid off/on toggle \
         (before fix: 0 frames; after: ≥1)"
    );
}
