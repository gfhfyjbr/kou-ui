//! Runtime: the per-process owner of the fiber tree, scope arena and the
//! pending-update queue.
//!
//! Hooks talk to the runtime through a thread-local pointer set during a
//! scope's render. The reconciler then drains the queue, re-renders dirty
//! scopes and produces a fresh batch of mutations.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use slotmap::SlotMap;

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

/// Shared, single-threaded runtime state.
#[derive(Debug, Default)]
pub struct Runtime {
    pub scopes: SlotMap<ScopeId, ScopeState>,
    pub dirty: Vec<ScopeId>,
    pub updates: Vec<PendingUpdate>,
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

/// Install `ctx` as the active render for the duration of `f`.
///
/// Hooks called inside `f` will resolve their target scope through it.
pub fn with_active_render<R>(ctx: ActiveRender, f: impl FnOnce() -> R) -> R {
    ACTIVE_RENDER.with(|cell| {
        let prev = cell.borrow_mut().replace(ctx);
        let result = std::panic::AssertUnwindSafe(f);
        let result = std::panic::catch_unwind(result);
        *cell.borrow_mut() = prev;
        match result {
            Ok(v) => v,
            Err(p) => std::panic::resume_unwind(p),
        }
    })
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
