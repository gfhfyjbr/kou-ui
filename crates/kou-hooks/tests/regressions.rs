//! Regression tests for verified hook bugs:
//!
//! 1. `use_animation_frame_when` arming a host callback on an inline
//!    (non-deferring) runtime ran user code mid-render → BorrowMutError
//!    swallowed as a fake "component panicked".
//! 2. `use_memo` with non-reflexive deps (NaN) recomputed the
//!    freshly-initialised slot and panicked on the drained `compute` cell.
//! 3. `use_deferred_value` with non-reflexive input enqueued one TRANSITION
//!    catch-up per render — an unbounded update storm.
//! 4. `use_async_value`'s stale poll consumed (and dropped) a fresh
//!    worker's result before the staleness check → stuck `Loading` forever.
//! 6. `use_on_unmount` kept only the FIRST render's closure → stale
//!    captures at cleanup.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

use kou_core::{
    Element, NoOpRenderer, Reconciler, SchedulerCallback, SchedulerRuntime, WorkBudget, component,
    div, text,
};
use kou_hooks::{
    Setter, use_animation_frame_when, use_async_value, use_deferred_value, use_memo,
    use_on_unmount, use_state,
};

// ── #1: use_animation_frame_when on an inline (SyncRuntime) host ──────────

thread_local! {
    static SYNC_ANIM_RENDER_COMPLETED: Cell<bool> = const { Cell::new(false) };
}

fn sync_anim_app() -> Element {
    let (_frames, setter) = use_state(|| 0u32);
    // On the default SyncRuntime the host used to run this callback INLINE
    // while the runtime RefCell was borrowed — the setter call then
    // panicked with a BorrowMutError, unwinding the whole render.
    use_animation_frame_when(true, move |_elapsed_ms| {
        setter.update(|n| *n += 1);
    });
    // Reached only if the hook above did not blow up the render.
    SYNC_ANIM_RENDER_COMPLETED.with(|c| c.set(true));
    text("ok")
}

#[test]
fn animation_frame_when_is_noop_on_inline_host() {
    SYNC_ANIM_RENDER_COMPLETED.with(|c| c.set(false));

    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(sync_anim_app));

    assert!(
        SYNC_ANIM_RENDER_COMPLETED.with(|c| c.get()),
        "render must complete on a plain Reconciler — the hook must bail \
         instead of running the callback inline mid-render"
    );
}

// ── #2: use_memo with non-reflexive deps (NaN) ────────────────────────────

thread_local! {
    static MEMO_VALUE: Cell<Option<f64>> = const { Cell::new(None) };
}

fn memo_nan_app() -> Element {
    let value = use_memo(f32::NAN, || 42.0f64);
    MEMO_VALUE.with(|c| c.set(Some(value)));
    text(format!("{value}"))
}

#[test]
fn memo_with_nan_deps_mounts_without_panic() {
    MEMO_VALUE.with(|c| c.set(None));

    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(memo_nan_app));

    assert_eq!(
        MEMO_VALUE.with(|c| c.get()),
        Some(42.0),
        "first render must not recompute the freshly-initialised memo slot \
         (NaN deps fail the self-comparison)"
    );
}

// ── #3: use_deferred_value with non-reflexive input stays bounded ─────────

thread_local! {
    static DEFERRED_NAN_SETTER: Cell<Option<Setter<u32>>> = const { Cell::new(None) };
}

fn deferred_nan_app() -> Element {
    let (n, setter) = use_state(|| 0u32);
    DEFERRED_NAN_SETTER.with(|c| c.set(Some(setter)));
    let _deferred = use_deferred_value(f32::NAN);
    text(format!("n={n}"))
}

#[test]
fn deferred_nan_does_not_stack_catch_up_updates() {
    DEFERRED_NAN_SETTER.with(|c| c.set(None));

    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(deferred_nan_app));

    let setter = DEFERRED_NAN_SETTER
        .with(|c| {
            let v = c.take();
            c.set(v.clone());
            v
        })
        .unwrap();

    // Each blocking re-render used to enqueue ANOTHER transition catch-up
    // (NaN != NaN every render). With the in-flight guard at most one
    // catch-up is parked at any time, no matter how many renders happen
    // before the transition lane drains.
    for _ in 0..5 {
        setter.update(|n| *n += 1);
        rec.tick();
        let queued = rec.runtime().inner.borrow().updates.len();
        assert_eq!(
            queued, 1,
            "exactly one transition catch-up may be in flight, got {queued}"
        );
    }

    // Drain the transition lane with a bounded budget: each applied
    // catch-up re-enqueues one (NaN keeps looping — documented
    // limitation), so an unlimited flush would never finish. The queue
    // must stay bounded throughout the churn.
    rec.tick_concurrent(WorkBudget::for_duration(
        std::time::Duration::from_millis(5),
    ));
    assert!(
        rec.runtime().inner.borrow().updates.len() <= 1,
        "catch-up queue must stay bounded across concurrent drains"
    );
}

// ── #4: use_async_value stale poll must not eat fresh results ─────────────

/// In-process queue acting as a stand-in for the TUI loop's wake-up adapter.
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

static ASYNC_WORKER_DONE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static ASYNC_RESULT: Cell<Option<u32>> = const { Cell::new(None) };
}

fn async_app() -> Element {
    let (dep, _setter) = use_state(|| 7u32);
    let value = use_async_value(*dep, |d| {
        let result = d * 10;
        ASYNC_WORKER_DONE.store(true, Ordering::SeqCst);
        result
    });
    ASYNC_RESULT.with(|c| c.set(value.ready().copied()));
    text("async")
}

#[test]
fn async_value_survives_stale_poll_racing_fast_worker() {
    ASYNC_WORKER_DONE.store(false, Ordering::SeqCst);
    ASYNC_RESULT.with(|c| c.set(None));

    let host = TestHostRuntime::default();
    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.runtime().set_host_runtime(Box::new(host.clone()));
    rec.mount(component(async_app));

    // The mount render arms a poll with the PRE-effect generation snapshot
    // (the effect's `set_cell` bump hasn't committed yet). Wait until the
    // fast worker has finished and its result is parked in the channel.
    while !ASYNC_WORKER_DONE.load(Ordering::SeqCst) {
        std::thread::yield_now();
    }
    // The worker thread sends right after `compute` returns; give it a
    // moment so the message is in the channel when the stale poll runs.
    std::thread::sleep(std::time::Duration::from_millis(50));

    // Run the stale poll BEFORE any tick. Before the fix it consumed the
    // fresh worker's message, saw the generation mismatch, and dropped it
    // — leaving the resource stuck on Loading forever.
    for cb in host.drain() {
        cb();
    }

    // Pump tick → drain → tick until the value lands (or we give up).
    for _ in 0..10 {
        rec.tick();
        if ASYNC_RESULT.with(|c| c.get()).is_some() {
            break;
        }
        for cb in host.drain() {
            cb();
        }
    }

    assert_eq!(
        ASYNC_RESULT.with(|c| c.get()),
        Some(70),
        "the genuine worker result must not be dropped by a stale poll"
    );
}

// ── #6: use_on_unmount runs the LAST render's closure ─────────────────────

thread_local! {
    static SHOW_CHILD: Cell<bool> = const { Cell::new(true) };
    static CHILD_CAPTURE: Cell<i32> = const { Cell::new(0) };
    static UNMOUNT_SEEN: Cell<i32> = const { Cell::new(-1) };
    static CHILD_SETTER: Cell<Option<Setter<u32>>> = const { Cell::new(None) };
    static PARENT_SETTER: Cell<Option<Setter<u32>>> = const { Cell::new(None) };
}

fn unmount_child() -> Element {
    let (n, setter) = use_state(|| 0u32);
    CHILD_SETTER.with(|c| c.set(Some(setter)));
    // Capture whatever the "model" holds during THIS render — the cleanup
    // must observe the latest render's capture, not the first one's.
    let captured = CHILD_CAPTURE.with(|c| c.get());
    use_on_unmount(move || UNMOUNT_SEEN.with(|c| c.set(captured)));
    text(format!("child n={n}"))
}

fn unmount_parent() -> Element {
    let (_n, setter) = use_state(|| 0u32);
    PARENT_SETTER.with(|c| c.set(Some(setter)));
    if SHOW_CHILD.with(|c| c.get()) {
        div().child(component(unmount_child)).build()
    } else {
        div().build()
    }
}

#[test]
fn unmount_runs_latest_closure_not_first_renders() {
    SHOW_CHILD.with(|c| c.set(true));
    CHILD_CAPTURE.with(|c| c.set(1));
    UNMOUNT_SEEN.with(|c| c.set(-1));
    CHILD_SETTER.with(|c| c.set(None));
    PARENT_SETTER.with(|c| c.set(None));

    let mut rec = Reconciler::new(NoOpRenderer::new());
    rec.mount(component(unmount_parent));

    // Re-render the child with a fresh capture.
    CHILD_CAPTURE.with(|c| c.set(2));
    let child_setter = CHILD_SETTER
        .with(|c| {
            let v = c.take();
            c.set(v.clone());
            v
        })
        .unwrap();
    child_setter.update(|n| *n += 1);
    rec.tick();

    // Unmount the child.
    SHOW_CHILD.with(|c| c.set(false));
    let parent_setter = PARENT_SETTER
        .with(|c| {
            let v = c.take();
            c.set(v.clone());
            v
        })
        .unwrap();
    parent_setter.update(|n| *n += 1);
    rec.tick();

    assert_eq!(
        UNMOUNT_SEEN.with(|c| c.get()),
        2,
        "cleanup must run the LAST render's closure (capture=2), \
         not the first render's (capture=1)"
    );
}
