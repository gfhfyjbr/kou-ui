//! Runtime: the per-process owner of the fiber tree, scope arena, the
//! pending-update queue and the lane bookkeeping consumed by the scheduler.
//!
//! Hooks talk to the runtime through a thread-local pointer set during a
//! scope's render. The reconciler then drains the queue, re-renders dirty
//! scopes and produces a fresh batch of mutations.
//!
//! Each pending update carries a [`Lane`] tag — by default the lane is
//! whatever [`scheduler::current_lane`] reports (i.e. `Lane::DEFAULT`
//! outside any `start_transition` block). Blocking lanes
//! ([`Lane::BLOCKING`]) flush inside [`Reconciler::tick`]; concurrent lanes
//! ([`Lane::CONCURRENT`]) are time-sliced through
//! [`Reconciler::tick_concurrent`].

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;
use slotmap::SlotMap;

use crate::element::ContextValue;
use crate::fiber::FiberId;
use crate::scheduler::{
    DynRuntime, Lane, SchedulerCallback, SchedulerRuntime, SyncRuntime, TaskQueue, current_lane,
};
use crate::scope::{HookStorage, ScopeId, ScopeState};

/// Update closure operating on a single hook slot's `Any` payload.
pub type UpdateFn = Box<dyn FnOnce(&mut dyn Any) + 'static>;

/// One pending state update enqueued by a setter.
pub struct PendingUpdate {
    pub scope: ScopeId,
    pub hook_index: usize,
    /// Lane the update was tagged with — usually the value of
    /// [`current_lane`] at the moment the setter fired.
    pub lane: Lane,
    pub apply: UpdateFn,
}

impl std::fmt::Debug for PendingUpdate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingUpdate")
            .field("scope", &self.scope)
            .field("hook_index", &self.hook_index)
            .field("lane", &self.lane)
            .finish_non_exhaustive()
    }
}

/// Snapshot of a context value visible to the currently-rendering component:
/// the [`FiberId`] of the providing fiber plus a clone of the value.
pub struct ContextEntry {
    pub provider: FiberId,
    pub type_name: &'static str,
    pub value: Box<dyn ContextValue>,
}

impl std::fmt::Debug for ContextEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContextEntry")
            .field("provider", &self.provider)
            .field("type_name", &self.type_name)
            .finish()
    }
}

/// Shared, single-threaded runtime state.
#[derive(Debug)]
pub struct Runtime {
    pub scopes: SlotMap<ScopeId, ScopeState>,
    /// Per-scope union of pending lanes. A scope is "dirty" iff it has a
    /// non-empty entry here.
    pub pending_lanes: FxHashMap<ScopeId, Lane>,
    /// Concurrent (yieldable) work queue — populated lazily from
    /// `pending_lanes` when concurrent lanes are added.
    pub concurrent_queue: TaskQueue,
    pub updates: Vec<PendingUpdate>,
    /// Contexts visible to the currently-rendering component. Populated by
    /// the reconciler before each component render; drained by `use_context`.
    pub current_contexts: FxHashMap<TypeId, ContextEntry>,
    /// Subscriptions registered by `use_context` during the current render.
    /// Reconciler flushes these into the provider fibers' subscriber sets
    /// after the render completes.
    pub pending_subscriptions: Vec<(FiberId, ScopeId)>,
    /// Host adapter for waking the scheduler from outside a tick.
    host_runtime: DynRuntime,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            scopes: SlotMap::with_key(),
            pending_lanes: FxHashMap::default(),
            concurrent_queue: TaskQueue::new(),
            updates: Vec::new(),
            current_contexts: FxHashMap::default(),
            pending_subscriptions: Vec::new(),
            host_runtime: DynRuntime(Box::new(SyncRuntime)),
        }
    }
}

impl Runtime {
    pub fn new() -> Self {
        Self::default()
    }

    /// Install the host's [`SchedulerRuntime`] (replaces the default
    /// [`SyncRuntime`]).
    pub fn set_host_runtime(&mut self, runtime: Box<dyn SchedulerRuntime>) {
        self.host_runtime = DynRuntime(runtime);
    }

    /// Ask the host to wake the scheduler on its next tick.
    pub fn request_host_callback(&self, callback: SchedulerCallback) {
        self.host_runtime.0.request_callback(callback);
    }

    /// Ask the host to invoke `callback` at or after `at`. Hosts without a
    /// timer queue fall back to next-tick delivery — see
    /// [`SchedulerRuntime::request_callback_at`].
    pub fn request_host_callback_at(&self, at: std::time::Instant, callback: SchedulerCallback) {
        self.host_runtime.0.request_callback_at(at, callback);
    }

    /// Whether the installed host runtime defers callbacks to a later loop
    /// turn — see [`SchedulerRuntime::defers_callbacks`].
    pub fn host_defers_callbacks(&self) -> bool {
        self.host_runtime.0.defers_callbacks()
    }

    /// Insert an empty scope and return its id.
    pub fn allocate_scope(&mut self) -> ScopeId {
        self.scopes.insert(ScopeState::new())
    }

    pub fn deallocate_scope(&mut self, id: ScopeId) {
        self.scopes.remove(id);
        self.pending_lanes.remove(&id);
        self.concurrent_queue.drop_scope(id);
        self.updates.retain(|u| u.scope != id);
    }

    /// Mark `scope` as needing a re-render at `lane` (combined into any
    /// existing pending lanes). No-op if `scope` is not allocated.
    pub fn mark_dirty_with_lane(&mut self, scope: ScopeId, lane: Lane) {
        if lane.is_empty() {
            return;
        }
        if !self.scopes.contains_key(scope) {
            return;
        }
        let entry = self.pending_lanes.entry(scope).or_insert(Lane::empty());
        *entry |= lane;
        if lane.is_concurrent() {
            self.concurrent_queue.push(scope, lane);
        }
    }

    /// Default-priority mark, kept for backwards-compatible callers that
    /// don't care about lanes (most internal paths).
    pub fn mark_dirty(&mut self, scope: ScopeId) {
        self.mark_dirty_with_lane(scope, Lane::DEFAULT);
    }

    /// Enqueue a state update, applying [`current_lane`] to it.
    pub fn enqueue_update(&mut self, update: PendingUpdate) {
        let PendingUpdate {
            scope,
            lane: lane_hint,
            ..
        } = &update;
        let scope = *scope;
        let lane = if lane_hint.is_empty() {
            current_lane()
        } else {
            *lane_hint
        };
        let with_lane = PendingUpdate { lane, ..update };
        self.updates.push(with_lane);
        self.mark_dirty_with_lane(scope, lane);
    }

    /// Drain pending updates whose lane intersects `mask`, applying each to
    /// its target slot.
    pub fn drain_updates_for_lanes(&mut self, mask: Lane) {
        if self.updates.is_empty() {
            return;
        }
        // Two-pass split: keep updates whose lane is *not* in mask.
        let mut keep = Vec::with_capacity(self.updates.len());
        let updates = std::mem::take(&mut self.updates);
        for u in updates {
            if u.lane.intersects(mask) {
                if let Some(scope) = self.scopes.get_mut(u.scope)
                    && let Some(slot) = scope.hooks.get_slot_mut(u.hook_index)
                {
                    (u.apply)(&mut *slot.value);
                }
            } else {
                keep.push(u);
            }
        }
        self.updates = keep;
    }

    /// Take the list of scopes with any pending lane in `mask`, clearing
    /// those bits. Scopes that still carry other pending lanes remain in
    /// the map.
    pub fn take_dirty_for_lanes(&mut self, mask: Lane) -> Vec<(ScopeId, Lane)> {
        if self.pending_lanes.is_empty() {
            return Vec::new();
        }
        let mut taken = Vec::new();
        let mut remove: Vec<ScopeId> = Vec::new();
        for (scope, pending) in self.pending_lanes.iter_mut() {
            let matched = *pending & mask;
            if matched.is_empty() {
                continue;
            }
            taken.push((*scope, matched));
            *pending -= matched;
            if pending.is_empty() {
                remove.push(*scope);
            }
        }
        for scope in remove {
            self.pending_lanes.remove(&scope);
        }
        taken
    }

    /// Has any scope a pending blocking lane?
    pub fn has_blocking_work(&self) -> bool {
        self.pending_lanes.values().any(|lane| lane.is_blocking())
    }

    /// Has any scope a pending concurrent lane?
    pub fn has_concurrent_work(&self) -> bool {
        self.pending_lanes.values().any(|lane| lane.is_concurrent())
    }

    pub fn hooks_mut(&mut self, id: ScopeId) -> Option<&mut HookStorage> {
        self.scopes.get_mut(id).map(|s| &mut s.hooks)
    }
}

/// Clonable handle to a [`Runtime`].
///
/// Setters hold a clone of this handle so they can post updates back into the
/// queue from inside event listeners.
#[derive(Clone, Debug, Default)]
pub struct RuntimeHandle {
    pub inner: Rc<RefCell<Runtime>>,
}

impl RuntimeHandle {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(Runtime::new())),
        }
    }

    /// Install the host's [`SchedulerRuntime`].
    pub fn set_host_runtime(&self, runtime: Box<dyn SchedulerRuntime>) {
        self.inner.borrow_mut().set_host_runtime(runtime);
    }

    /// Ask the host to invoke `callback` on its next event-loop turn.
    pub fn request_host_callback(&self, callback: SchedulerCallback) {
        self.inner.borrow().request_host_callback(callback);
    }

    /// Ask the host to invoke `callback` at or after `at` — see
    /// [`SchedulerRuntime::request_callback_at`].
    pub fn request_host_callback_at(&self, at: std::time::Instant, callback: SchedulerCallback) {
        self.inner.borrow().request_host_callback_at(at, callback);
    }

    /// Whether the installed host runtime defers callbacks to a later loop
    /// turn — see [`SchedulerRuntime::defers_callbacks`].
    pub fn host_defers_callbacks(&self) -> bool {
        self.inner.borrow().host_defers_callbacks()
    }

    /// Enqueue a state update on the current lane (i.e. whatever
    /// [`current_lane`] says — `Lane::DEFAULT` outside a transition).
    pub fn enqueue_update<F>(&self, scope: ScopeId, hook_index: usize, apply: F)
    where
        F: FnOnce(&mut dyn Any) + 'static,
    {
        self.enqueue_update_with_lane(scope, hook_index, current_lane(), apply);
    }

    /// Enqueue a state update on an explicit lane (used by signals and the
    /// transition helpers that bypass the thread-local).
    pub fn enqueue_update_with_lane<F>(
        &self,
        scope: ScopeId,
        hook_index: usize,
        lane: Lane,
        apply: F,
    ) where
        F: FnOnce(&mut dyn Any) + 'static,
    {
        self.inner.borrow_mut().enqueue_update(PendingUpdate {
            scope,
            hook_index,
            lane,
            apply: Box::new(apply),
        });
    }

    /// Mark a scope dirty at [`current_lane`] without touching any hook slot.
    pub fn mark_dirty(&self, scope: ScopeId) {
        self.inner
            .borrow_mut()
            .mark_dirty_with_lane(scope, current_lane());
    }

    /// Mark a scope dirty at an explicit lane (signals use this).
    pub fn mark_dirty_with_lane(&self, scope: ScopeId, lane: Lane) {
        self.inner.borrow_mut().mark_dirty_with_lane(scope, lane);
    }
}

// ── Hook-side API ───────────────────────────────────────────────────────────

/// The per-render context exposed to hooks via a thread-local.
pub struct ActiveRender {
    pub scope: ScopeId,
    pub runtime: RuntimeHandle,
}

impl std::fmt::Debug for ActiveRender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActiveRender")
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}

thread_local! {
    static ACTIVE_RENDER: RefCell<Option<ActiveRender>> = const { RefCell::new(None) };
}

/// Install `ctx` as the active render for the duration of `f`. Returns the
/// result of `f`, or a `Box<dyn Any + Send>` payload if `f` panicked.
///
/// The thread-local is always restored to its previous value, even on
/// panic, so a failed component cannot leave the runtime in an
/// inconsistent state.
pub fn with_active_render<R>(ctx: ActiveRender, f: impl FnOnce() -> R) -> std::thread::Result<R> {
    ACTIVE_RENDER.with(|cell| {
        let prev = cell.borrow_mut().replace(ctx);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        *cell.borrow_mut() = prev;
        result
    })
}

/// Extract a printable message from a `catch_unwind` payload.
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<&'static str>() {
        message
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.as_str()
    } else {
        "<non-string panic payload>"
    }
}

/// Run `f` with mutable access to the active scope's hook storage and the
/// runtime handle. Panics if there is no active render.
///
/// `f` must not re-enter the runtime (no nested render, no event dispatch);
/// it holds the runtime's `RefMut` for its entire duration. Posting updates
/// from the returned setter is safe because the setter only captures a clone
/// of [`RuntimeHandle`] and borrows again later.
pub fn with_active_hooks<R>(f: impl FnOnce(ScopeId, &mut HookStorage, &RuntimeHandle) -> R) -> R {
    let (scope, runtime) = ACTIVE_RENDER.with(|cell| {
        let ctx_ref = cell.borrow();
        let ctx = ctx_ref
            .as_ref()
            .expect("hook called outside a component render");
        (ctx.scope, ctx.runtime.clone())
    });

    let mut inner = runtime.inner.borrow_mut();
    let hooks = &mut inner
        .scopes
        .get_mut(scope)
        .expect("active scope missing from runtime")
        .hooks;
    f(scope, hooks, &runtime)
}

/// Run `f` with a snapshot of the active render context: the rendering
/// scope plus a clone of the [`RuntimeHandle`].
///
/// Unlike [`with_active_hooks`], `f` does *not* receive a borrow on the
/// runtime — it can re-borrow the runtime as needed (for example, to look
/// up contexts or register subscriptions).
pub fn with_active_render_data<R>(f: impl FnOnce(ScopeId, &RuntimeHandle) -> R) -> R {
    let (scope, runtime) = ACTIVE_RENDER.with(|cell| {
        let ctx_ref = cell.borrow();
        let ctx = ctx_ref
            .as_ref()
            .expect("hook called outside a component render");
        (ctx.scope, ctx.runtime.clone())
    });
    f(scope, &runtime)
}

/// Returns the active scope id if a component is currently rendering on this
/// thread, otherwise `None`. Used by `kou-signals` to subscribe the active
/// component on `.get()`.
pub fn current_render_scope() -> Option<ScopeId> {
    ACTIVE_RENDER.with(|cell| cell.borrow().as_ref().map(|ctx| ctx.scope))
}

/// Returns a clone of the active runtime handle if a component is currently
/// rendering on this thread.
pub fn current_render_runtime() -> Option<RuntimeHandle> {
    ACTIVE_RENDER.with(|cell| cell.borrow().as_ref().map(|ctx| ctx.runtime.clone()))
}
