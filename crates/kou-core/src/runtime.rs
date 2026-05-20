//! Runtime: the per-process owner of the fiber tree, scope arena and the
//! pending-update queue.
//!
//! Hooks talk to the runtime through a thread-local pointer set during a
//! scope's render. The reconciler then drains the queue, re-renders dirty
//! scopes and produces a fresh batch of mutations.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;
use slotmap::SlotMap;

use crate::element::ContextValue;
use crate::fiber::FiberId;
use crate::scope::{HookStorage, ScopeId, ScopeState};

/// Update closure operating on a single hook slot's `Any` payload.
pub type UpdateFn = Box<dyn FnOnce(&mut dyn Any) + 'static>;

/// One pending state update enqueued by a setter.
pub struct PendingUpdate {
    pub scope: ScopeId,
    pub hook_index: usize,
    pub apply: UpdateFn,
}

impl std::fmt::Debug for PendingUpdate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingUpdate")
            .field("scope", &self.scope)
            .field("hook_index", &self.hook_index)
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
#[derive(Debug, Default)]
pub struct Runtime {
    pub scopes: SlotMap<ScopeId, ScopeState>,
    pub dirty: Vec<ScopeId>,
    pub updates: Vec<PendingUpdate>,
    /// Contexts visible to the currently-rendering component. Populated by
    /// the reconciler before each component render; drained by `use_context`.
    pub current_contexts: FxHashMap<TypeId, ContextEntry>,
    /// Subscriptions registered by `use_context` during the current render.
    /// Reconciler flushes these into the provider fibers' subscriber sets
    /// after the render completes.
    pub pending_subscriptions: Vec<(FiberId, ScopeId)>,
}

impl Runtime {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert an empty scope and return its id.
    pub fn allocate_scope(&mut self) -> ScopeId {
        self.scopes.insert(ScopeState::new())
    }

    pub fn deallocate_scope(&mut self, id: ScopeId) {
        self.scopes.remove(id);
    }

    pub fn mark_dirty(&mut self, id: ScopeId) {
        if let Some(scope) = self.scopes.get_mut(id)
            && !scope.dirty
        {
            scope.dirty = true;
            self.dirty.push(id);
        }
    }

    pub fn enqueue_update(&mut self, update: PendingUpdate) {
        let scope = update.scope;
        self.updates.push(update);
        self.mark_dirty(scope);
    }

    /// Apply all queued updates to their target slots.
    pub fn drain_updates(&mut self) {
        let updates = std::mem::take(&mut self.updates);
        for u in updates {
            if let Some(scope) = self.scopes.get_mut(u.scope)
                && let Some(slot) = scope.hooks.get_slot_mut(u.hook_index)
            {
                (u.apply)(&mut *slot.value);
            }
        }
    }

    /// Take the current dirty list and clear `dirty` flags.
    pub fn take_dirty(&mut self) -> Vec<ScopeId> {
        let dirty = std::mem::take(&mut self.dirty);
        for &id in &dirty {
            if let Some(scope) = self.scopes.get_mut(id) {
                scope.dirty = false;
            }
        }
        dirty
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

    pub fn enqueue_update<F>(&self, scope: ScopeId, hook_index: usize, apply: F)
    where
        F: FnOnce(&mut dyn Any) + 'static,
    {
        self.inner.borrow_mut().enqueue_update(PendingUpdate {
            scope,
            hook_index,
            apply: Box::new(apply),
        });
    }

    pub fn mark_dirty(&self, scope: ScopeId) {
        self.inner.borrow_mut().mark_dirty(scope);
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
