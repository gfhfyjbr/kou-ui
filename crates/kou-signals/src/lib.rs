//! Fine-grained reactive primitives for kou-ui — Phase 3.
//!
//! Signals are an **opt-in** complement to the hook-based default. Where
//! `use_state` re-renders the whole component on every change, a signal
//! only wakes the *specific* scopes that have called `.get()` on it. A
//! subscription lasts from the first `.get()` until the scope unmounts —
//! it is *not* refreshed per render, so a scope that read the signal once
//! keeps being woken even if a later render skips the read. Dead scopes
//! are pruned lazily on notify. Coupled with [`Lane`](kou_core::Lane),
//! signals make transition-style UIs cheap to author without giving up the
//! React-shaped programming model.
//!
//! ```ignore
//! use kou_signals::use_signal;
//!
//! fn counter() -> Element {
//!     let count = use_signal(|| 0i32);
//!     let onclick = {
//!         let count = count.clone();
//!         move |_| count.update(|n| *n += 1)
//!     };
//!     button().on_click(onclick).child(text(format!("{}", count.get()))).build()
//! }
//! ```

#![deny(missing_debug_implementations)]

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use kou_core::{
    Lane, RuntimeHandle, ScopeId, current_lane, current_render_runtime, current_render_scope,
    with_active_hooks,
};

// ── Signal core ────────────────────────────────────────────────────────────

/// Inner state of a signal, shared between every clone.
struct SignalCore<T> {
    value: RefCell<T>,
    /// Scopes that have read this signal via `.get()` and should be
    /// re-rendered when it changes. Entries persist until the scope
    /// unmounts; dead scopes are pruned lazily during [`Signal::notify`].
    subscribers: RefCell<FxHashSet<ScopeId>>,
}

impl<T: fmt::Debug> fmt::Debug for SignalCore<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignalCore")
            .field("value", &self.value)
            .field("subscribers", &self.subscribers.borrow().len())
            .finish_non_exhaustive()
    }
}

/// A reactive cell: cheap to clone, observed by every scope that called
/// [`Signal::get`] during its last render.
pub struct Signal<T: 'static> {
    core: Rc<SignalCore<T>>,
    runtime: RuntimeHandle,
}

impl<T: 'static> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self {
            core: Rc::clone(&self.core),
            runtime: self.runtime.clone(),
        }
    }
}

impl<T: fmt::Debug + 'static> fmt::Debug for Signal<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Signal")
            .field("core", &self.core)
            .finish_non_exhaustive()
    }
}

impl<T: 'static> Signal<T> {
    /// Construct a signal independent of any component scope. Notifies use
    /// the runtime carried inside the signal.
    pub fn new_with_runtime(value: T, runtime: RuntimeHandle) -> Self {
        Self {
            core: Rc::new(SignalCore {
                value: RefCell::new(value),
                subscribers: RefCell::new(FxHashSet::default()),
            }),
            runtime,
        }
    }

    /// Replace the value and wake all subscribers under [`current_lane`].
    pub fn set(&self, value: T) {
        *self.core.value.borrow_mut() = value;
        self.notify(current_lane());
    }

    /// Mutate the value in place and wake all subscribers under
    /// [`current_lane`].
    pub fn update<F: FnOnce(&mut T)>(&self, f: F) {
        f(&mut *self.core.value.borrow_mut());
        self.notify(current_lane());
    }

    /// Replace the value and wake subscribers under a specific lane.
    pub fn set_with_lane(&self, value: T, lane: Lane) {
        *self.core.value.borrow_mut() = value;
        self.notify(lane);
    }

    /// Mutate the value and wake subscribers under a specific lane.
    pub fn update_with_lane<F: FnOnce(&mut T)>(&self, f: F, lane: Lane) {
        f(&mut *self.core.value.borrow_mut());
        self.notify(lane);
    }

    /// Number of scopes currently subscribed.
    pub fn subscriber_count(&self) -> usize {
        self.core.subscribers.borrow().len()
    }

    fn notify(&self, lane: Lane) {
        if lane.is_empty() {
            return;
        }
        // Snapshot subscribers so we don't hold the borrow while the runtime
        // mutates dirty bookkeeping (a notify can transitively schedule
        // more signals).
        let subs: Vec<ScopeId> = self.core.subscribers.borrow().iter().copied().collect();
        // Prune subscribers whose scope has unmounted — without this a
        // long-lived signal accumulates dead ScopeIds unboundedly.
        let mut dead: Vec<ScopeId> = Vec::new();
        for scope in subs {
            let alive = self.runtime.inner.borrow().scopes.contains_key(scope);
            if alive {
                self.runtime.mark_dirty_with_lane(scope, lane);
            } else {
                dead.push(scope);
            }
        }
        if !dead.is_empty() {
            let mut subscribers = self.core.subscribers.borrow_mut();
            for scope in dead {
                subscribers.remove(&scope);
            }
        }
    }

    fn subscribe(&self, scope: ScopeId) {
        self.core.subscribers.borrow_mut().insert(scope);
    }
}

impl<T: Clone + 'static> Signal<T> {
    /// Read the value, subscribing the active render scope (if any).
    ///
    /// Outside a render — and outside the renderer's main thread — this is
    /// equivalent to [`Signal::peek`].
    pub fn get(&self) -> T {
        if let Some(scope) = current_render_scope() {
            self.subscribe(scope);
        }
        self.core.value.borrow().clone()
    }

    /// Read the value without subscribing.
    pub fn peek(&self) -> T {
        self.core.value.borrow().clone()
    }
}

// ── Hook integration ───────────────────────────────────────────────────────

/// Storage cell for [`use_signal`]: the same `Signal<T>` allocated on the
/// first render, returned by `.clone()` on every subsequent render.
struct SignalHandle<T: 'static> {
    signal: Signal<T>,
}

impl<T: fmt::Debug + 'static> fmt::Debug for SignalHandle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignalHandle")
            .field("signal", &self.signal)
            .finish()
    }
}

/// Allocate a [`Signal<T>`] in the active component's hook tape, returning a
/// stable clone of the same handle on every subsequent render.
///
/// Equivalent to `use_state` for signal-driven components — but the signal
/// is reactive on `.get()`, not on hook-slot rerun, so unrelated state
/// changes elsewhere in the component do *not* invalidate the signal's
/// subscriber set.
pub fn use_signal<T, F>(init: F) -> Signal<T>
where
    T: 'static,
    F: FnOnce() -> T,
{
    let init = Cell::new(Some(init));
    with_active_hooks(|_scope, hooks, runtime| {
        let cell = hooks.next::<SignalHandle<T>, _>(|| {
            let factory = init.take().expect("use_signal init taken twice");
            SignalHandle {
                signal: Signal::new_with_runtime(factory(), runtime.clone()),
            }
        });
        cell.signal.clone()
    })
}

/// Create a signal outside any component, using the **currently-active**
/// runtime. Useful for top-level globals when the renderer is already
/// running.
///
/// Returns `None` if called outside an active render and without a host
/// runtime installed.
pub fn signal_with_active_runtime<T: 'static>(initial: T) -> Option<Signal<T>> {
    let runtime = current_render_runtime()?;
    Some(Signal::new_with_runtime(initial, runtime))
}

// ── Computed (use_memo for signals) ────────────────────────────────────────

/// Read-only derived signal — recomputes when any of the signals it reads
/// via [`Signal::get`] changes.
///
/// Phase 3 keeps the implementation deliberately minimal: the derived
/// closure runs on every read. A future revision can cache its output and
/// invalidate it only when an upstream signal notifies.
pub struct Computed<T> {
    compute: Rc<dyn Fn() -> T>,
}

impl<T> Clone for Computed<T> {
    fn clone(&self) -> Self {
        Self {
            compute: Rc::clone(&self.compute),
        }
    }
}

impl<T> fmt::Debug for Computed<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Computed").finish_non_exhaustive()
    }
}

impl<T> Computed<T> {
    pub fn get(&self) -> T {
        (self.compute)()
    }
}

/// Build a derived signal from a closure that reads other signals.
pub fn computed<T, F>(f: F) -> Computed<T>
where
    T: 'static,
    F: Fn() -> T + 'static,
{
    Computed {
        compute: Rc::new(f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kou_core::{Reconciler, RuntimeHandle, with_lane};

    /// A signal with no subscribers fires no work.
    #[test]
    fn no_subscribers_no_marks() {
        let rt = RuntimeHandle::new();
        let sig = Signal::new_with_runtime(0i32, rt.clone());
        sig.set(5);
        assert_eq!(sig.peek(), 5);
        assert!(!rt.inner.borrow().has_blocking_work());
    }

    /// `peek` does not subscribe; `get` does.
    #[test]
    fn peek_vs_get() {
        let rt = RuntimeHandle::new();
        let sig = Signal::new_with_runtime("a".to_string(), rt.clone());
        assert_eq!(sig.peek(), "a");
        // We can't easily exercise `get` here without an active render — see
        // the reconciler-backed test below for that path.
        assert_eq!(sig.subscriber_count(), 0);
    }

    /// Setting under TRANSITION marks subscribers on the concurrent queue.
    #[test]
    fn set_with_lane_routes_to_correct_queue() {
        let rt = RuntimeHandle::new();
        let scope = rt.inner.borrow_mut().allocate_scope();
        let sig = Signal::new_with_runtime(0i32, rt.clone());
        sig.subscribe(scope);

        sig.set_with_lane(1, Lane::TRANSITION);
        assert!(rt.inner.borrow().has_concurrent_work());
        assert!(!rt.inner.borrow().has_blocking_work());

        sig.set_with_lane(2, Lane::DEFAULT);
        assert!(rt.inner.borrow().has_blocking_work());
    }

    /// `current_lane`-aware notify uses the thread-local lane.
    #[test]
    fn notify_uses_current_lane() {
        let rt = RuntimeHandle::new();
        let scope = rt.inner.borrow_mut().allocate_scope();
        let sig = Signal::new_with_runtime(0i32, rt.clone());
        sig.subscribe(scope);

        with_lane(Lane::TRANSITION, || {
            sig.set(7);
        });
        assert!(rt.inner.borrow().has_concurrent_work());
    }

    /// Dead scopes are pruned from the subscriber set on notify — a
    /// long-lived signal must not accumulate unmounted ScopeIds forever.
    #[test]
    fn notify_prunes_dead_subscribers() {
        let rt = RuntimeHandle::new();
        let alive = rt.inner.borrow_mut().allocate_scope();
        let dead = rt.inner.borrow_mut().allocate_scope();
        let sig = Signal::new_with_runtime(0i32, rt.clone());
        sig.subscribe(alive);
        sig.subscribe(dead);
        assert_eq!(sig.subscriber_count(), 2);

        rt.inner.borrow_mut().deallocate_scope(dead);
        sig.set(1);

        // The dead scope is gone from the subscriber set; the live one is
        // still subscribed and was marked dirty.
        assert_eq!(sig.subscriber_count(), 1);
        assert!(rt.inner.borrow().has_blocking_work());
    }

    /// Empty lane = no notification (defensive: should be unreachable in
    /// practice because thread-local defaults to DEFAULT).
    #[test]
    fn empty_lane_skipped() {
        let rt = RuntimeHandle::new();
        let scope = rt.inner.borrow_mut().allocate_scope();
        let sig = Signal::new_with_runtime(0i32, rt.clone());
        sig.subscribe(scope);
        sig.set_with_lane(1, Lane::empty());
        assert!(!rt.inner.borrow().has_blocking_work());
        assert!(!rt.inner.borrow().has_concurrent_work());
    }

    // Reconciler smoke test — exercises `get` on an active render path.
    //
    // `kou_core::component` requires `Fn + Copy`, so all state shared
    // between the test driver and the component is parked in thread-locals.
    #[test]
    fn signal_inside_render_subscribes_and_rerenders() {
        use std::cell::Cell as TLCell;

        thread_local! {
            static RENDER_COUNT: TLCell<u32> = const { TLCell::new(0) };
            static SIGNAL_HOLDER: RefCell<Option<Signal<i32>>> = const { RefCell::new(None) };
        }

        fn app() -> kou_core::Element {
            RENDER_COUNT.with(|c| c.set(c.get() + 1));
            let sig = use_signal(|| 0i32);
            SIGNAL_HOLDER.with(|h| *h.borrow_mut() = Some(sig.clone()));
            // Touch `.get()` so the component subscribes.
            let _ = sig.get();
            kou_core::Element::Text(format!("count={}", sig.peek()))
        }

        // Reset thread-local state between runs (test executor may reuse
        // threads).
        RENDER_COUNT.with(|c| c.set(0));
        SIGNAL_HOLDER.with(|h| *h.borrow_mut() = None);

        let mut reconciler = Reconciler::new(kou_core::NoOpRenderer::new());
        reconciler.mount(kou_core::component(app));
        assert_eq!(RENDER_COUNT.with(|c| c.get()), 1);

        let sig = SIGNAL_HOLDER
            .with(|h| h.borrow().clone())
            .expect("first render must publish the signal handle");
        sig.set(1);

        reconciler.tick();
        assert_eq!(RENDER_COUNT.with(|c| c.get()), 2);
    }
}
