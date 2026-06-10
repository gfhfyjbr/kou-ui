//! Hooks for kou-ui.
//!
//! Hooks are plain functions that talk to the active component's hook tape
//! via the runtime's thread-local handle. They must be called in the same
//! order on every render — the storage indexes them by call sequence.
//!
//! Phase 1 surface: `use_state`, `use_effect`.
//! Phase 2 surface adds: `use_memo`, `use_ref` (and, in a separate module,
//! `use_context`).
//! Phase 1.5 surface adds: lifecycle helpers (`use_mounted`, `use_on_unmount`,
//! `use_timeout`, `use_interval`, `use_animation_frame`) and DOM-flavored
//! hooks (`use_node_ref`, `use_focus`, `use_focus_within`, `use_window_size`,
//! `use_media_query`, `use_controlled_input`).

#![deny(missing_debug_implementations)]

use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use kou_core::{
    Lane, NodeRef, RuntimeHandle, ScopeId, with_active_hooks, with_active_render_data, with_lane,
};
use kou_events::DomEvent;
use kou_renderer::HostId;

use crate::element::EventHandlerFn;

mod element {
    //! Type alias mirroring `kou_core::element::EventCallback` — re-introduced
    //! here so `use_controlled_input` returns the exact same shape the
    //! builder accepts via `ElementBuilder::on`.
    use std::rc::Rc;

    use kou_events::DomEvent;
    use kou_renderer::HostId;

    pub type EventHandlerFn = Rc<dyn Fn(&DomEvent<HostId>)>;
}

// ── use_state ──────────────────────────────────────────────────────────────

/// Internal storage shape for a state hook.
struct StateCell<T> {
    value: T,
}

impl<T: fmt::Debug> fmt::Debug for StateCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StateCell")
            .field("value", &self.value)
            .finish()
    }
}

/// Snapshot of a state hook for one render.
///
/// Derefs to `T`; cloned on every render so changing the underlying cell on
/// the next render produces a new snapshot.
#[derive(Clone)]
pub struct State<T: Clone> {
    value: T,
}

impl<T: Clone> State<T> {
    pub fn get(&self) -> &T {
        &self.value
    }

    pub fn into_inner(self) -> T {
        self.value
    }
}

impl<T: Clone> Deref for State<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: Clone + fmt::Debug> fmt::Debug for State<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("State").field("value", &self.value).finish()
    }
}

impl<T: Clone + fmt::Display> fmt::Display for State<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(f)
    }
}

/// Setter for a state hook. Cloneable, holds a handle to the runtime.
pub struct Setter<T: 'static> {
    scope: ScopeId,
    hook_index: usize,
    runtime: RuntimeHandle,
    _ph: PhantomData<fn(T)>,
}

impl<T: 'static> Clone for Setter<T> {
    fn clone(&self) -> Self {
        Self {
            scope: self.scope,
            hook_index: self.hook_index,
            runtime: self.runtime.clone(),
            _ph: PhantomData,
        }
    }
}

impl<T: 'static> fmt::Debug for Setter<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Setter")
            .field("scope", &self.scope)
            .field("hook_index", &self.hook_index)
            .finish_non_exhaustive()
    }
}

impl<T: 'static> Setter<T> {
    /// Replace the current value.
    pub fn set(&self, value: T) {
        let v = Some(value);
        let cell = Cell::new(v);
        let hook = self.hook_index;
        self.runtime.enqueue_update(self.scope, hook, move |slot| {
            if let Some(cell_data) = slot.downcast_mut::<StateCell<T>>()
                && let Some(v) = cell.take()
            {
                cell_data.value = v;
            }
        });
    }

    /// Functional update: read current value, replace with the result.
    pub fn update<F>(&self, f: F)
    where
        F: FnOnce(&mut T) + 'static,
    {
        let f_cell = Cell::new(Some(f));
        let hook = self.hook_index;
        self.runtime.enqueue_update(self.scope, hook, move |slot| {
            if let Some(cell_data) = slot.downcast_mut::<StateCell<T>>()
                && let Some(f) = f_cell.take()
            {
                f(&mut cell_data.value);
            }
        });
    }
}

/// React's `useState`.
pub fn use_state<T, F>(init: F) -> (State<T>, Setter<T>)
where
    T: Clone + 'static,
    F: FnOnce() -> T,
{
    with_active_hooks(|scope, hooks, runtime| {
        let hook_index = hooks.cursor();
        let cell = hooks.next::<StateCell<T>, _>(|| StateCell { value: init() });
        let snapshot = cell.value.clone();
        (
            State { value: snapshot },
            Setter {
                scope,
                hook_index,
                runtime: runtime.clone(),
                _ph: PhantomData,
            },
        )
    })
}

// ── use_effect ──────────────────────────────────────────────────────────────

/// Storage cell for an effect hook: keeps the last-seen dependency tuple.
struct EffectCell {
    last_deps: Option<Box<dyn DepsAny>>,
}

impl fmt::Debug for EffectCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EffectCell").finish_non_exhaustive()
    }
}

trait DepsAny: std::any::Any {
    fn eq_any(&self, other: &dyn DepsAny) -> bool;
    fn as_any(&self) -> &dyn std::any::Any;
}

impl<T: PartialEq + 'static> DepsAny for T {
    fn eq_any(&self, other: &dyn DepsAny) -> bool {
        other
            .as_any()
            .downcast_ref::<T>()
            .is_some_and(|o| self == o)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Run `effect` if `deps` differs from the previously stored value.
///
/// **`deps` must have reflexive equality** (`d == d`). Values that compare
/// unequal to themselves — notably floats containing `NaN` — look "changed"
/// on every render, so the effect re-fires each time (and hooks built on
/// top, like [`use_async_value`], re-spawn their work). Hash the float bits
/// or round-trip through `to_bits()` if you need float-shaped deps.
///
/// Phase 1 simplification: the effect runs *during* render, not after commit.
/// Phase 2 will move effects into a post-commit queue, matching React.
pub fn use_effect<D, F>(deps: D, effect: F)
where
    D: PartialEq + Clone + 'static,
    F: FnOnce(),
{
    let effect = Rc::new(Cell::new(Some(effect)));
    let should_run = with_active_hooks(|_scope, hooks, _runtime| {
        let cell = hooks.next::<EffectCell, _>(|| EffectCell { last_deps: None });
        let new_box: Box<dyn DepsAny> = Box::new(deps.clone());
        let changed = match &cell.last_deps {
            None => true,
            Some(prev) => !prev.eq_any(new_box.as_ref()),
        };
        cell.last_deps = Some(new_box);
        changed
    });
    if should_run && let Some(callback) = effect.take() {
        callback();
    }
}

// ── use_memo ───────────────────────────────────────────────────────────────

/// Storage cell for a memo hook: the last-seen dependency tuple plus the
/// cached value.
struct MemoCell<D, T> {
    deps: D,
    value: T,
}

impl<D, T> fmt::Debug for MemoCell<D, T>
where
    D: fmt::Debug,
    T: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoCell")
            .field("deps", &self.deps)
            .field("value", &self.value)
            .finish()
    }
}

/// Cache the result of `compute` keyed by `deps`. The closure runs on the
/// first render and every time `deps` changes; otherwise the previously
/// produced value is cloned.
///
/// **`deps` must have reflexive equality** (`d == d`). Values that compare
/// unequal to themselves — notably floats containing `NaN` — look "changed"
/// on every render and force a recompute each time. Hash the float bits or
/// round-trip through `to_bits()` if you need float-shaped deps.
pub fn use_memo<T, D, F>(deps: D, compute: F) -> T
where
    T: Clone + 'static,
    D: PartialEq + Clone + 'static,
    F: FnOnce() -> T,
{
    let compute = Cell::new(Some(compute));
    with_active_hooks(|_scope, hooks, _runtime| {
        let cell = hooks.next::<MemoCell<D, T>, _>(|| {
            let initial = compute.take().expect("compute taken twice on init");
            let value = initial();
            MemoCell {
                deps: deps.clone(),
                value,
            }
        });
        // `compute` is `None` when the init closure above just ran — the
        // freshly-initialised slot must not recompute even if `deps` fails
        // a self-comparison (non-reflexive equality, e.g. NaN).
        if cell.deps != deps
            && let Some(recompute) = compute.take()
        {
            cell.deps = deps.clone();
            cell.value = recompute();
        }
        cell.value.clone()
    })
}

// ── use_ref ────────────────────────────────────────────────────────────────

/// A render-stable mutable cell.
///
/// Cloning a [`Ref`] returns another handle to the same underlying cell.
/// Mutating the contained value via [`Ref::set`] / [`Ref::borrow_mut`] does
/// **not** mark the owning component as dirty — that's the whole point of
/// `use_ref`: bypass the reactive system when you need raw imperative state
/// (a focus target, an interval handle, a draft buffer, …).
pub struct Ref<T> {
    inner: Rc<RefCell<T>>,
}

impl<T> Clone for Ref<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

impl<T> fmt::Debug for Ref<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ref").finish_non_exhaustive()
    }
}

impl<T> Ref<T> {
    pub fn borrow(&self) -> std::cell::Ref<'_, T> {
        self.inner.borrow()
    }

    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, T> {
        self.inner.borrow_mut()
    }

    pub fn set(&self, value: T) {
        *self.inner.borrow_mut() = value;
    }
}

impl<T> Ref<T>
where
    T: Clone,
{
    /// Convenience: returns a clone of the contained value.
    pub fn get(&self) -> T {
        self.inner.borrow().clone()
    }
}

/// Storage cell for a `use_ref` hook — a single `Rc<RefCell<T>>` shared
/// between every render of the owning component.
struct RefCell1<T>(Rc<RefCell<T>>);

impl<T> fmt::Debug for RefCell1<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RefCell1").finish_non_exhaustive()
    }
}

/// Allocate a mutable cell on first render and return a stable handle to it
/// every render after.
pub fn use_ref<T, F>(init: F) -> Ref<T>
where
    T: 'static,
    F: FnOnce() -> T,
{
    let init = Cell::new(Some(init));
    with_active_hooks(|_scope, hooks, _runtime| {
        let cell = hooks.next::<RefCell1<T>, _>(|| {
            let factory = init.take().expect("init taken twice");
            RefCell1(Rc::new(RefCell::new(factory())))
        });
        Ref {
            inner: Rc::clone(&cell.0),
        }
    })
}

// ── use_context ────────────────────────────────────────────────────────────

/// Read the nearest [`provide`](kou_core::provide)-d value of type `T`.
///
/// Returns `None` if no ancestor provides `T`. Subscribes the current
/// component to the providing fiber, so a fresh value re-renders the reader.
///
/// `use_context` does **not** take a hook slot — unlike `use_state`, it can
/// be called conditionally without breaking the rules-of-hooks invariant.
/// The subscription is rebuilt from scratch on every render.
pub fn use_context<T>() -> Option<T>
where
    T: Clone + 'static,
{
    with_active_render_data(|scope, runtime| {
        let mut inner = runtime.inner.borrow_mut();
        let entry = inner.current_contexts.get(&TypeId::of::<T>())?;
        let cloned = entry.value.as_any().downcast_ref::<T>()?.clone();
        let provider = entry.provider;
        inner.pending_subscriptions.push((provider, scope));
        Some(cloned)
    })
}

// ── Lifecycle / timer helpers ──────────────────────────────────────────────

/// Run `cb` exactly once, on the component's first render.
///
/// Implemented on top of [`use_effect`] with an empty (unit) dependency tuple:
/// the deps never change after the first render, so the effect fires once.
pub fn use_mounted<F>(cb: F)
where
    F: FnOnce() + 'static,
{
    let cb_cell = Cell::new(Some(cb));
    use_effect((), move || {
        if let Some(cb) = cb_cell.take() {
            cb();
        }
    });
}

/// Drop guard whose [`Drop`] impl runs the user callback. Stored in a
/// `use_ref` slot so it lives for as long as the owning fiber.
struct UnmountGuard {
    cleanup: Option<Box<dyn FnOnce()>>,
}

impl fmt::Debug for UnmountGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UnmountGuard").finish_non_exhaustive()
    }
}

impl Drop for UnmountGuard {
    fn drop(&mut self) {
        if let Some(cb) = self.cleanup.take() {
            cb();
        }
    }
}

/// Register `cb` to fire when the owning component unmounts.
///
/// Implemented via a [`Drop`] guard parked in a [`use_ref`] slot — the guard
/// is allocated once on first render and stays alive across renders, while
/// the stored closure is **refreshed on every render** so cleanup runs the
/// latest render's capture, not a stale first-render one. When the fiber's
/// hook storage is dropped (on unmount), the guard's `Drop` runs the
/// callback. This survives panics in render: as long as the hook tape
/// itself unwinds, the cleanup still runs.
pub fn use_on_unmount<F>(cb: F)
where
    F: FnOnce() + 'static,
{
    let guard = use_ref(|| UnmountGuard { cleanup: None });
    guard.borrow_mut().cleanup = Some(Box::new(cb));
}

/// Shared state behind [`use_timeout`]. Parked in a `use_ref` slot via an
/// `Rc` so the armed host callback can hold a `Weak` — unmounting the
/// component drops the slot, the upgrade fails, and the timer is cancelled
/// for free.
struct TimeoutState {
    deadline: Instant,
    cb: Option<Box<dyn FnOnce()>>,
    fired: bool,
    armed: bool,
}

/// Run `cb` once, `ms` milliseconds after the component first rendered.
///
/// The countdown starts on the first render and is **not** restarted by
/// re-renders; the stored closure *is* refreshed every render, so when the
/// timer fires it runs the latest render's capture, not a stale one.
/// Unmounting before the deadline cancels the timer.
///
/// On hosts with a timer queue (TUI) the event loop sleeps until the
/// deadline — a pending timeout costs one wake-up, not a 60 Hz poll. On
/// inline hosts without an event loop ([`SyncRuntime`](kou_core::SyncRuntime),
/// i.e. bare unit tests) there is nowhere to park a timer, so the hook is a
/// no-op there.
pub fn use_timeout<F>(ms: u32, cb: F)
where
    F: FnOnce() + 'static,
{
    let slot = use_ref(|| {
        Rc::new(RefCell::new(TimeoutState {
            deadline: Instant::now() + Duration::from_millis(u64::from(ms)),
            cb: None,
            fired: false,
            armed: false,
        }))
    })
    .get();

    {
        let mut s = slot.borrow_mut();
        if !s.fired {
            s.cb = Some(Box::new(cb));
        }
    }

    let need_arm = {
        let mut s = slot.borrow_mut();
        let arm = !s.armed;
        s.armed = true;
        arm
    };
    if need_arm {
        let runtime = with_active_render_data(|_scope, runtime| runtime.clone());
        if !runtime.host_defers_callbacks() {
            return;
        }
        let at = slot.borrow().deadline;
        let weak = Rc::downgrade(&slot);
        runtime.request_host_callback_at(
            at,
            Box::new(move || {
                let Some(state) = weak.upgrade() else {
                    return; // component unmounted — timer cancelled
                };
                let cb = {
                    let mut s = state.borrow_mut();
                    s.fired = true;
                    s.cb.take()
                };
                if let Some(cb) = cb {
                    cb();
                }
            }),
        );
    }
}

/// Shared state behind [`use_interval`] — see [`TimeoutState`] for the
/// `Rc`-in-`use_ref` / `Weak`-in-callback cancellation scheme.
struct IntervalState {
    period: Duration,
    next_at: Instant,
    cb: Rc<dyn Fn()>,
    armed: bool,
}

/// Run `cb` every `ms` milliseconds until the component unmounts.
///
/// The first beat lands `ms` after the first render. The closure is
/// refreshed every render (no stale captures) and a changed `ms` takes
/// effect from the next beat. When the loop falls behind (long render,
/// suspended laptop) missed beats are skipped rather than burst-fired.
///
/// Same host requirements as [`use_timeout`]: real cadence on hosts with a
/// timer queue (TUI), no-op on inline test runtimes.
pub fn use_interval<F>(ms: u32, cb: F)
where
    F: Fn() + 'static,
{
    let period = Duration::from_millis(u64::from(ms.max(1)));
    let cb: Rc<dyn Fn()> = Rc::new(cb);
    let cb_for_init = cb.clone();
    let slot = use_ref(|| {
        Rc::new(RefCell::new(IntervalState {
            period,
            next_at: Instant::now() + period,
            cb: cb_for_init,
            armed: false,
        }))
    })
    .get();

    {
        let mut s = slot.borrow_mut();
        s.period = period;
        s.cb = cb;
    }

    let need_arm = {
        let mut s = slot.borrow_mut();
        let arm = !s.armed;
        s.armed = true;
        arm
    };
    if need_arm {
        let runtime = with_active_render_data(|_scope, runtime| runtime.clone());
        if !runtime.host_defers_callbacks() {
            return;
        }
        let at = slot.borrow().next_at;
        arm_interval(&runtime, Rc::downgrade(&slot), at);
    }
}

/// Park the next interval beat on the host timer queue. Re-arms itself
/// after every beat; the chain dies when the `Weak` stops upgrading
/// (component unmounted).
fn arm_interval(runtime: &RuntimeHandle, state: Weak<RefCell<IntervalState>>, at: Instant) {
    let chained_runtime = runtime.clone();
    runtime.request_host_callback_at(
        at,
        Box::new(move || {
            let Some(strong) = state.upgrade() else {
                return; // component unmounted — interval cancelled
            };
            // Clone the callback out so user code runs without the state
            // borrowed — it may re-render this very component.
            let cb = strong.borrow().cb.clone();
            cb();
            let next = {
                let mut s = strong.borrow_mut();
                let now = Instant::now();
                let mut next = s.next_at + s.period;
                if next <= now {
                    next = now + s.period;
                }
                s.next_at = next;
                next
            };
            arm_interval(&chained_runtime, state, next);
        }),
    );
}

/// Shared state behind [`use_animation_frame`].
struct AnimationFrameState {
    start: Instant,
    cb: Rc<dyn Fn(f64)>,
    armed: bool,
}

/// Run `cb` on every animation frame (every host loop turn, ~16 ms on TUI
/// with default [`LaunchOptions`](https://docs.rs/kou-tui)), passing the
/// elapsed time since mount in milliseconds.
///
/// Unlike [`use_animation_frame_when`], the loop runs unconditionally from
/// mount to unmount and does **not** need the callback to update state to
/// stay alive — the chain re-arms itself directly on the host queue. The
/// closure is refreshed every render, so it always sees the latest capture.
/// Prefer [`use_animation_frame_when`] when the animation has an on/off
/// switch: a parked-but-inactive `use_animation_frame` still wakes the host
/// loop every frame.
///
/// No-op on inline hosts without an event loop (bare unit tests).
pub fn use_animation_frame<F>(cb: F)
where
    F: Fn(f64) + 'static,
{
    let cb: Rc<dyn Fn(f64)> = Rc::new(cb);
    let cb_for_init = cb.clone();
    let slot = use_ref(|| {
        Rc::new(RefCell::new(AnimationFrameState {
            start: Instant::now(),
            cb: cb_for_init,
            armed: false,
        }))
    })
    .get();

    let need_arm = {
        let mut s = slot.borrow_mut();
        s.cb = cb;
        let arm = !s.armed;
        s.armed = true;
        arm
    };
    if need_arm {
        let runtime = with_active_render_data(|_scope, runtime| runtime.clone());
        if !runtime.host_defers_callbacks() {
            return;
        }
        arm_animation_frame(&runtime, Rc::downgrade(&slot));
    }
}

/// Request the next animation-frame turn. The chain re-arms itself every
/// frame and dies when the owning component unmounts.
fn arm_animation_frame(runtime: &RuntimeHandle, state: Weak<RefCell<AnimationFrameState>>) {
    let chained_runtime = runtime.clone();
    runtime.request_host_callback(Box::new(move || {
        let Some(strong) = state.upgrade() else {
            return; // component unmounted — frame loop stops
        };
        let (cb, elapsed) = {
            let s = strong.borrow();
            (s.cb.clone(), s.start.elapsed().as_secs_f64() * 1000.0)
        };
        cb(elapsed);
        arm_animation_frame(&chained_runtime, state);
    }));
}

// ── use_animation_frame_when ────────────────────────────────────────────────

/// Shared state behind [`use_animation_frame_when`]: the wall-clock start
/// of the current animation plus a monotonically-increasing version
/// counter. Every render bumps the version; queued callbacks compare
/// against the version snapshot they captured at arm time and bail out
/// if they're stale.
struct AnimFrameState {
    start: Option<std::time::Instant>,
    version: u64,
}

impl fmt::Debug for AnimFrameState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnimFrameState")
            .field("version", &self.version)
            .field("running", &self.start.is_some())
            .finish_non_exhaustive()
    }
}

/// While `active` is `true`, fire `callback(elapsed_ms)` once per host
/// animation frame.
///
/// `elapsed_ms` is measured from the moment `active` first became true —
/// i.e. the start of the current animation run. As soon as `active`
/// flips back to `false`, the frame loop stops and the elapsed counter
/// resets, so the next `true` flip begins a fresh animation.
///
/// On TUI this drives every iteration of [`launch_with_options`] (~16 ms by
/// default — see `LaunchOptions::poll_timeout`). On web / native it will
/// route through `requestAnimationFrame` / `winit::ControlFlow` once those
/// adapters land.
///
/// The callback typically calls a [`Setter::set`] / [`Setter::update`] to
/// move some component state forward by one frame; that flips the scope
/// dirty, the next loop iteration's `tick` re-renders, and — if `active`
/// is still true — the next render re-arms the frame request.
///
/// **Why we don't deduplicate by an "is scheduled" flag**: dedup races
/// with rapid state changes. If the previous animation's `active=false`
/// render leaves a stale callback parked in the host queue, and *then*
/// the user toggles the animation back on before that queue is drained,
/// a dedup-aware hook would refuse to arm a fresh frame — the stale
/// callback runs, bails out on the version mismatch, and nothing is
/// left to drive the next render. Animation stalls. Instead, every
/// render arms a new callback; stale ones cheaply skip via the version
/// check, the latest one runs.
///
/// No-op on inline hosts without an event loop
/// ([`SyncRuntime`](kou_core::SyncRuntime), i.e. bare unit tests): there
/// the host would run the callback *inline mid-render*, while the runtime
/// is borrowed — any setter call inside `callback` would panic.
pub fn use_animation_frame_when<F>(active: bool, callback: F)
where
    F: Fn(f64) + 'static,
{
    let state = use_ref(|| AnimFrameState {
        start: None,
        version: 0,
    });
    let (start_at, version, should_schedule) = {
        let mut s = state.borrow_mut();
        s.version = s.version.wrapping_add(1);
        if active {
            if s.start.is_none() {
                s.start = Some(std::time::Instant::now());
            }
            (s.start.unwrap(), s.version, true)
        } else {
            s.start = None;
            (std::time::Instant::now(), s.version, false)
        }
    };

    if should_schedule {
        let runtime = with_active_render_data(|_scope, runtime| runtime.clone());
        if !runtime.host_defers_callbacks() {
            return;
        }
        let cb = Rc::new(callback);
        let state_cell = state.clone();
        runtime.request_host_callback(Box::new(move || {
            // Stale-frame guard: skip if the hook re-rendered (version
            // bumped) or the animation stopped (`start` cleared).
            let still_alive = {
                let s = state_cell.borrow();
                s.version == version && s.start.is_some()
            };
            if !still_alive {
                return;
            }
            let elapsed = start_at.elapsed().as_secs_f64() * 1000.0;
            cb(elapsed);
        }));
    }
}

// ── DOM-flavored hooks ─────────────────────────────────────────────────────

/// Allocate a [`NodeRef`] once on first render and return a stable clone of
/// the same handle every render. Pair with
/// [`ElementBuilder::node_ref`](kou_core::ElementBuilder::node_ref).
pub fn use_node_ref() -> NodeRef {
    let cell = use_ref(NodeRef::new);
    cell.borrow().clone()
}

/// Whether the given node currently has keyboard focus.
///
/// Phase 1.5 stub — the renderer's focus tracker isn't wired into hooks yet.
/// Returns a render-stable [`Ref<bool>`] that always reads `false`. Real
/// implementation lands in Phase 2.5 once `Renderer::focused_node()` is
/// observable from user space.
pub fn use_focus(_node_ref: &NodeRef) -> Ref<bool> {
    use_ref(|| false)
}

/// Whether the given node or any of its descendants currently has focus.
///
/// Phase 1.5 stub — see [`use_focus`].
pub fn use_focus_within(_node_ref: &NodeRef) -> Ref<bool> {
    use_ref(|| false)
}

/// Current window / viewport size in logical pixels.
///
/// Phase 1.5 stub — returns `(0, 0)`. The TUI renderer exposes
/// `kou_ui::tui::terminal_size()` today; future work routes it through this
/// hook so resize triggers a re-render.
pub fn use_window_size() -> Ref<(u32, u32)> {
    use_ref(|| (0u32, 0u32))
}

/// Whether the given CSS media query matches.
///
/// Phase 1.5 stub — always reports `false`. The web renderer will wire this
/// to `window.matchMedia` in Phase 4.
pub fn use_media_query(_query: &str) -> Ref<bool> {
    use_ref(|| false)
}

/// Controlled text input helper.
///
/// Returns the current value (as a [`State<String>`] snapshot) and an
/// [`EventHandlerFn`] you pass to
/// [`ElementBuilder::on(EventKind::Input, …)`](kou_core::ElementBuilder::on).
/// The handler reads the input's reported value and writes it back via the
/// state setter — making the input *controlled* (the model wins on every
/// render).
///
/// ```ignore
/// let (value, on_input) = use_controlled_input("");
/// input()
///     .text()
///     .value(value.borrow().clone())
///     .on(EventKind::Input, on_input);
/// ```
pub fn use_controlled_input(initial: impl Into<String>) -> (State<String>, EventHandlerFn) {
    let initial = Cell::new(Some(initial.into()));
    let (value, setter) = use_state(|| {
        initial
            .take()
            .expect("initial value taken twice on first render")
    });
    let handler: EventHandlerFn = Rc::new(move |event: &DomEvent<HostId>| {
        if let DomEvent::Input(input_event) = event {
            setter.set(input_event.value.clone());
        }
    });
    (value, handler)
}

// ── use_transition ─────────────────────────────────────────────────────────

/// Cloneable handle returned by [`use_transition`]: call it to enter a
/// transition, passing the state-mutating closure that should run on the
/// [`Lane::TRANSITION`] lane.
///
/// While the transition's renders are pending, [`use_transition`]'s `bool`
/// reads `true`, so the component can show a "loading" affordance.
pub struct StartTransition {
    pending_in: Setter<bool>,
    pending_out: Setter<bool>,
}

impl Clone for StartTransition {
    fn clone(&self) -> Self {
        Self {
            pending_in: self.pending_in.clone(),
            pending_out: self.pending_out.clone(),
        }
    }
}

impl fmt::Debug for StartTransition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartTransition").finish_non_exhaustive()
    }
}

impl StartTransition {
    /// Run `body` immediately, but tag every state update it triggers with
    /// [`Lane::TRANSITION`] so the reconciler can time-slice them.
    ///
    /// The component's `is_pending` flag flips to `true` on the spot (sync
    /// lane) and back to `false` once the transition's own updates land —
    /// the off-flip is itself enqueued on the transition lane, so it
    /// processes strictly after every user-visible transition update.
    pub fn run<F: FnOnce() + 'static>(&self, body: F) {
        // The "on" flip is sync — the user sees the pending UI right away.
        self.pending_in.set(true);
        // Tag every setter call inside `body` with TRANSITION via the
        // thread-local current-lane stack.
        let setter_out = self.pending_out.clone();
        with_lane(Lane::TRANSITION, move || {
            // Drop guard: the final transition-lane update flips `pending`
            // back off after the user's transition updates have been
            // processed — and must be enqueued even if `body` panics,
            // otherwise `is_pending` would read `true` forever. The guard
            // drops inside `with_lane`, so the off-flip stays on the
            // TRANSITION lane on both the normal and the unwind path.
            struct PendingOff(Setter<bool>);
            impl Drop for PendingOff {
                fn drop(&mut self) {
                    self.0.set(false);
                }
            }
            let _off = PendingOff(setter_out);
            body();
        });
    }
}

/// React's `useTransition`.
///
/// Returns `(is_pending, start)`. Calling `start.run(|| { … })` flips
/// `is_pending` to `true`, runs the closure under [`Lane::TRANSITION`], and
/// schedules `is_pending` back to `false` after the transition's renders
/// complete.
pub fn use_transition() -> (bool, StartTransition) {
    let (is_pending, setter) = use_state(|| false);
    let start = StartTransition {
        pending_in: setter.clone(),
        pending_out: setter,
    };
    (*is_pending, start)
}

// ── use_deferred_value ─────────────────────────────────────────────────────

/// Snapshot kept in the deferred-value hook slot: the latest value we have
/// committed to render under, plus the most recent input we observed.
struct DeferredCell<T> {
    /// Value we last published (== what `use_deferred_value` returns).
    committed: T,
    /// Most recent `value` argument we saw — used to detect changes without
    /// requiring `PartialEq` on the deferred slot itself.
    last_input: T,
    /// Whether a TRANSITION catch-up update is already enqueued and not yet
    /// applied. While one is in flight, new inputs only refresh
    /// `last_input` — the in-flight update commits whatever the latest
    /// input is at apply time, so a single update suffices.
    catch_up_pending: bool,
}

impl<T: fmt::Debug> fmt::Debug for DeferredCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeferredCell")
            .field("committed", &self.committed)
            .field("last_input", &self.last_input)
            .field("catch_up_pending", &self.catch_up_pending)
            .finish()
    }
}

/// React's `useDeferredValue`.
///
/// Returns the previously-committed value while a *new* `value` is being
/// caught up on the transition lane: the new value is enqueued as a
/// transition-lane update, so urgent work (typing, clicks) keeps flowing
/// while expensive subtrees driven by the deferred value are recomputed in
/// the background.
///
/// When the transition lane drains, the next render of the owning component
/// sees `last_input == committed` and the function simply returns the
/// up-to-date value.
///
/// **`value` must have reflexive equality** (`v == v`). Values that compare
/// unequal to themselves — notably floats containing `NaN` — look like a
/// fresh input on every render, so the hook keeps a catch-up cycling on the
/// transition lane forever (one in-flight update at a time, but the lane
/// never goes idle). Hash the float bits or round-trip through `to_bits()`
/// if you need float-shaped values.
pub fn use_deferred_value<T>(value: T) -> T
where
    T: Clone + PartialEq + 'static,
{
    let value_for_hook = value.clone();
    let initial = Cell::new(Some(value));
    let (committed, should_enqueue, scope, hook_index, runtime) =
        with_active_hooks(move |scope, hooks, runtime| {
            let hook_index = hooks.cursor();
            let cell = hooks.next::<DeferredCell<T>, _>(|| {
                let v = initial
                    .take()
                    .expect("initial deferred value taken twice on first render");
                DeferredCell {
                    committed: v.clone(),
                    last_input: v,
                    catch_up_pending: false,
                }
            });
            let new_input = cell.last_input != value_for_hook;
            if new_input {
                cell.last_input = value_for_hook;
            }
            // Only one catch-up in flight at a time: it reads `last_input`
            // at apply time, so later inputs piggyback on it instead of
            // stacking one queued update per render.
            let should_enqueue = new_input && !cell.catch_up_pending;
            if should_enqueue {
                cell.catch_up_pending = true;
            }
            (
                cell.committed.clone(),
                should_enqueue,
                scope,
                hook_index,
                runtime.clone(),
            )
        });

    if should_enqueue {
        // Enqueue the catch-up under the TRANSITION lane: it runs after
        // every blocking-lane update has been processed, leaving the
        // deferred subtree on the latest value.
        runtime.enqueue_update_with_lane(scope, hook_index, Lane::TRANSITION, move |slot| {
            if let Some(cell) = slot.downcast_mut::<DeferredCell<T>>() {
                cell.committed = cell.last_input.clone();
                cell.catch_up_pending = false;
            }
        });
    }
    committed
}

// ── use_async_value + Suspense ─────────────────────────────────────────────

/// Result of an asynchronously-computed value bound to a component.
///
/// Returned by [`use_async_value`] and [`use_suspense_resource`]. The hook
/// owns a worker thread that runs the supplied compute function; the value
/// is [`AsyncValue::Loading`] until the worker returns, then transitions to
/// [`AsyncValue::Ready`].
///
/// When the dependencies change while a worker is still in flight, the
/// in-flight result is dropped (the receiver is replaced and a generation
/// guard double-checks anything that races through), and a fresh worker is
/// spawned for the new dependencies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsyncValue<T> {
    /// Background computation is currently running.
    Loading,
    /// Background computation finished; carries the latest result.
    Ready(T),
}

impl<T> AsyncValue<T> {
    /// `true` while the worker is still running.
    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }

    /// Borrowed access to the computed value, if any.
    pub fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            Self::Loading => None,
        }
    }
}

/// Per-hook storage cell for [`use_async_value`]. Pairs the current
/// generation with the latest value seen for it; the generation gates
/// stale results from late-returning workers.
struct AsyncCell<T> {
    generation: u64,
    value: AsyncValue<T>,
}

impl<T> Clone for AsyncCell<T>
where
    T: Clone,
{
    fn clone(&self) -> Self {
        Self {
            generation: self.generation,
            value: self.value.clone(),
        }
    }
}

impl<T> fmt::Debug for AsyncCell<T>
where
    T: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AsyncCell")
            .field("generation", &self.generation)
            .field("value", &self.value)
            .finish()
    }
}

/// Run `compute(deps)` on a worker thread and re-run whenever `deps`
/// changes.
///
/// While the worker is running, the hook returns [`AsyncValue::Loading`].
/// When the worker thread sends its result through an internal channel, the
/// UI thread picks it up on the next animation frame and the hook returns
/// [`AsyncValue::Ready`] with the value.
///
/// Each `deps` change spawns a fresh worker; results from abandoned workers
/// are silently dropped — the receiver is replaced and a generation guard
/// double-checks anything that races through.
///
/// **`deps` must have reflexive equality** (`d == d`). Values that compare
/// unequal to themselves — notably floats containing `NaN` — look "changed"
/// on every render, so the hook spawns a fresh worker thread per render and
/// never settles. Hash the float bits or round-trip through `to_bits()` if
/// you need float-shaped deps.
///
/// Standalone form — use this when there is no Suspense boundary in scope.
/// Inside a [`suspense`] tree, prefer [`use_suspense_resource`], which also
/// registers the loading state with the surrounding boundary.
pub fn use_async_value<D, T, F>(deps: D, compute: F) -> AsyncValue<T>
where
    D: Clone + PartialEq + Send + 'static,
    T: Clone + Send + 'static,
    F: FnOnce(D) -> T + Send + 'static,
{
    use std::sync::mpsc;
    use std::thread;

    let (cell, set_cell) = use_state(|| AsyncCell::<T> {
        generation: 0,
        value: AsyncValue::Loading,
    });
    // Bumped on every poll where the worker hasn't returned yet. Forces a
    // re-render so `use_animation_frame_when` re-arms; without this the
    // frame loop dies after the first poll (the callback would do nothing
    // → no setter call → no scope-dirty → no re-arm).
    let (_poll_tick, set_poll_tick) = use_state(|| 0u64);
    let receiver_slot = use_ref::<Option<mpsc::Receiver<(u64, T)>>, _>(|| None);
    let next_generation = use_ref(|| 0u64);

    use_effect(deps.clone(), {
        let set_cell = set_cell.clone();
        let receiver_slot = receiver_slot.clone();
        let next_generation = next_generation.clone();
        let deps_for_worker = deps;
        move || {
            let new_generation = {
                let mut generation = next_generation.borrow_mut();
                *generation += 1;
                *generation
            };
            let (sender, receiver) = mpsc::channel();
            *receiver_slot.borrow_mut() = Some(receiver);
            thread::spawn(move || {
                let result = compute(deps_for_worker);
                // Receiver may already have been replaced — the new worker
                // will overwrite us anyway, so SendError here is benign.
                drop(sender.send((new_generation, result)));
            });
            set_cell.set(AsyncCell {
                generation: new_generation,
                value: AsyncValue::Loading,
            });
        }
    });

    let snapshot = cell.get();
    let current_generation = snapshot.generation;
    let is_loading = snapshot.value.is_loading();
    let current_value = snapshot.value.clone();

    use_animation_frame_when(is_loading, {
        let receiver_slot = receiver_slot.clone();
        let next_generation = next_generation.clone();
        let set_cell = set_cell.clone();
        let set_poll_tick = set_poll_tick.clone();
        move |_elapsed_ms| {
            // Stale-snapshot guard — checked BEFORE touching the channel.
            // This poll captured the generation visible at render time; if
            // the effect has since spawned a newer worker (the generation
            // bump's re-render may not have committed yet), receiving here
            // would consume — and drop — the fresh worker's result, leaving
            // the resource stuck on `Loading` forever. Bail and let the
            // already-scheduled re-render arm a fresh poll.
            if *next_generation.borrow() != current_generation {
                return;
            }
            let received = receiver_slot
                .borrow()
                .as_ref()
                .and_then(|receiver| receiver.try_recv().ok());
            match received {
                Some((generation, value)) if generation == current_generation => {
                    set_cell.set(AsyncCell {
                        generation,
                        value: AsyncValue::Ready(value),
                    });
                }
                _ => {
                    // Worker hasn't returned yet — re-render so the next
                    // animation frame is re-armed.
                    set_poll_tick.update(|tick| *tick = tick.wrapping_add(1));
                }
            }
        }
    });

    current_value
}

// ── Suspense boundary ──────────────────────────────────────────────────────

/// Context value provided by a [`suspense`] boundary.
///
/// Descendants that load asynchronously call [`SuspenseScope::register`]
/// when they enter the loading state and [`SuspenseScope::unregister`] when
/// they leave it; the boundary watches the resulting counter and renders its
/// fallback whenever the count is non-zero.
///
/// You rarely construct or inspect this directly —
/// [`use_suspense_resource`] handles the registration for you.
#[derive(Clone, Debug)]
pub struct SuspenseScope {
    counter: Setter<u32>,
}

impl SuspenseScope {
    /// Increment the boundary's pending-count by one.
    pub fn register(&self) {
        self.counter
            .update(|count| *count = count.saturating_add(1));
    }

    /// Decrement the boundary's pending-count by one (saturating at zero).
    pub fn unregister(&self) {
        self.counter
            .update(|count| *count = count.saturating_sub(1));
    }
}

/// React-style Suspense boundary.
///
/// Renders `children()` while no descendant is loading. When any descendant
/// returns [`AsyncValue::Loading`] from [`use_suspense_resource`], the
/// boundary swaps in `fallback()` while keeping the children **mounted**
/// (hidden via `display: none`) so their hook state — including any in-flight
/// async work — survives across loading/ready transitions.
///
/// Both arguments are factories so each render starts from a fresh element
/// tree without requiring [`kou_core::Element`] to be `Clone`.
///
/// ```ignore
/// suspense(
///     || text("⏳ computing…"),
///     || vec![heavy_widget()],
/// )
/// ```
pub fn suspense<FB, CH>(fallback: FB, children: CH) -> kou_core::Element
where
    FB: Fn() -> kou_core::Element + 'static,
    CH: Fn() -> Vec<kou_core::Element> + 'static,
{
    use kou_core::{ComponentElement, Element, provide};

    // Marker so every `suspense()` call shares a component type id and the
    // reconciler treats them as the same component flavour across renders.
    struct SuspenseMarker;

    let fallback = Rc::new(fallback);
    let children = Rc::new(children);

    let render: Rc<dyn Fn() -> Element> = {
        let fallback = Rc::clone(&fallback);
        let children = Rc::clone(&children);
        Rc::new(move || -> Element {
            let (pending, set_pending) = use_state(|| 0u32);
            let scope = SuspenseScope {
                counter: set_pending,
            };
            let is_loading = *pending > 0;

            // Both children and fallback stay mounted on every render so
            // hook state (the in-flight worker, generation counters, …)
            // survives loading↔ready transitions. The fallback collapses
            // to a zero-width text node when the boundary is idle: a
            // Text→Text diff is a single `SetText` mutation in TUI, while
            // a `display: none` toggle would leave the previously-painted
            // fallback cells on screen until the next full repaint.
            //
            // It is the caller's responsibility to make `children` emit
            // visually-empty output while their own
            // [`use_suspense_resource`] is in the [`AsyncValue::Loading`]
            // state — otherwise the fallback overlaps with stale ready
            // output.
            let mut body = children();
            body.push(if is_loading {
                fallback()
            } else {
                kou_core::text("")
            });

            provide(scope, body)
        })
    };

    Element::Component(Box::new(ComponentElement {
        type_id: TypeId::of::<SuspenseMarker>(),
        debug_name: "Suspense",
        render,
        key: None,
    }))
}

/// Tracks register/unregister transitions against a [`SuspenseScope`] across
/// re-renders.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum SuspenseRegistration {
    /// First render — nothing to balance yet.
    Uninit,
    /// We have called `scope.register()` and owe a matching `unregister()`.
    Registered,
    /// Not loading, or no boundary in scope — nothing pending.
    Idle,
}

/// Same as [`use_async_value`], but also registers the loading state with
/// the nearest [`suspense`] boundary so the boundary's fallback shows while
/// the worker is running.
///
/// Falls back to [`use_async_value`] semantics (no registration) when there
/// is no boundary in scope.
///
/// **`deps` must have reflexive equality** — see [`use_async_value`].
pub fn use_suspense_resource<D, T, F>(deps: D, compute: F) -> AsyncValue<T>
where
    D: Clone + PartialEq + Send + 'static,
    T: Clone + Send + 'static,
    F: FnOnce(D) -> T + Send + 'static,
{
    let boundary = use_context::<SuspenseScope>();
    let value = use_async_value(deps, compute);
    let registration = use_ref(|| SuspenseRegistration::Uninit);

    let want_registered = value.is_loading() && boundary.is_some();
    let current = registration.get();
    let new_state = if want_registered {
        SuspenseRegistration::Registered
    } else {
        SuspenseRegistration::Idle
    };

    if current != new_state {
        match (current, new_state) {
            (
                SuspenseRegistration::Uninit | SuspenseRegistration::Idle,
                SuspenseRegistration::Registered,
            ) => {
                if let Some(scope) = &boundary {
                    scope.register();
                }
            }
            (SuspenseRegistration::Registered, SuspenseRegistration::Idle) => {
                if let Some(scope) = &boundary {
                    scope.unregister();
                }
            }
            _ => (),
        }
        registration.set(new_state);
    }

    let boundary_for_cleanup = boundary;
    let registration_for_cleanup = registration.clone();
    use_on_unmount(move || {
        if matches!(
            registration_for_cleanup.get(),
            SuspenseRegistration::Registered
        ) && let Some(scope) = boundary_for_cleanup
        {
            scope.unregister();
        }
    });

    value
}
