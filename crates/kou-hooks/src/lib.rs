//! Hooks for kou.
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
use std::rc::Rc;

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
        if cell.deps != deps {
            let recompute = compute.take().expect("compute taken twice on deps change");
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

impl UnmountGuard {
    fn new<F: FnOnce() + 'static>(cb: F) -> Self {
        Self {
            cleanup: Some(Box::new(cb)),
        }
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
/// is constructed once on first render and stays alive across renders. When
/// the fiber's hook storage is dropped (on unmount), the guard's `Drop` runs
/// the callback. This survives panics in render: as long as the hook tape
/// itself unwinds, the cleanup still runs.
pub fn use_on_unmount<F>(cb: F)
where
    F: FnOnce() + 'static,
{
    // Wrap the callback so only the first render's instance is moved into
    // the guard — subsequent renders see a populated slot and skip init.
    let cell = Cell::new(Some(cb));
    use_ref(move || {
        let cb = cell
            .take()
            .expect("use_ref init must run only once per component");
        UnmountGuard::new(cb)
    });
}

/// Run `cb` once after `ms` milliseconds.
///
/// Phase 1.5 stub: the runtime doesn't yet own a scheduler, so this is a
/// no-op. Phase 3+ will route the registration through
/// `kou-core`'s runtime so the timeout cancels cleanly on unmount.
pub fn use_timeout<F>(_ms: u32, _cb: F)
where
    F: FnOnce() + 'static,
{
    // TODO Phase 3+: register with the kou-core runtime scheduler.
}

/// Run `cb` every `ms` milliseconds.
///
/// Phase 1.5 stub — see [`use_timeout`].
pub fn use_interval<F>(_ms: u32, _cb: F)
where
    F: Fn() + 'static,
{
    // TODO Phase 3+: register with the kou-core runtime scheduler.
}

/// Run `cb` on every animation frame, passing the high-resolution timestamp
/// (DOMHighResTimeStamp, in milliseconds) of the frame.
///
/// Phase 1.5 stub — full implementation plugs into the platform's
/// `requestAnimationFrame` / `winit::ControlFlow` in Phase 4.5/6. Prefer
/// [`use_animation_frame_when`] for the Phase-3 host adapter, which works
/// on TUI today.
pub fn use_animation_frame<F>(_cb: F)
where
    F: Fn(f64) + 'static,
{
    // TODO Phase 4.5/6: hook into platform requestAnimationFrame / winit.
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
        let cb = Rc::new(callback);
        let state_cell = state.clone();
        let runtime = with_active_render_data(|_scope, runtime| runtime.clone());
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
/// `kou::tui::terminal_size()` today; future work routes it through this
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
pub fn use_controlled_input(
    initial: impl Into<String>,
) -> (State<String>, EventHandlerFn) {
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
            body();
            // Final transition-lane update: flips `pending` back off after
            // the user's transition updates have been processed.
            setter_out.set(false);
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
}

impl<T: fmt::Debug> fmt::Debug for DeferredCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeferredCell")
            .field("committed", &self.committed)
            .field("last_input", &self.last_input)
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
pub fn use_deferred_value<T>(value: T) -> T
where
    T: Clone + PartialEq + 'static,
{
    let value_for_hook = value.clone();
    let initial = Cell::new(Some(value.clone()));
    let (committed, new_input, scope, hook_index, runtime) =
        with_active_hooks(move |scope, hooks, runtime| {
            let hook_index = hooks.cursor();
            let cell = hooks.next::<DeferredCell<T>, _>(|| {
                let v = initial
                    .take()
                    .expect("initial deferred value taken twice on first render");
                DeferredCell {
                    committed: v.clone(),
                    last_input: v,
                }
            });
            let new_input = cell.last_input != value_for_hook;
            if new_input {
                cell.last_input = value_for_hook;
            }
            (
                cell.committed.clone(),
                new_input,
                scope,
                hook_index,
                runtime.clone(),
            )
        });

    if new_input {
        // Enqueue the catch-up under the TRANSITION lane: it runs after
        // every blocking-lane update has been processed, leaving the
        // deferred subtree on the latest value.
        runtime.enqueue_update_with_lane(scope, hook_index, Lane::TRANSITION, move |slot| {
            if let Some(cell) = slot.downcast_mut::<DeferredCell<T>>() {
                cell.committed = value;
            }
        });
    }
    committed
}
