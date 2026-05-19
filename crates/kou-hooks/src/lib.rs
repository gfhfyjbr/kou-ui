//! Hooks for kou (Phase 1: `use_state`, `use_effect`).
//!
//! Hooks are plain functions that talk to the active component's hook tape
//! via the runtime's thread-local handle. They must be called in the same
//! order on every render — the storage indexes them by call sequence.

#![deny(missing_debug_implementations)]

use std::cell::Cell;
use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;
use std::rc::Rc;

use kou_core::{RuntimeHandle, ScopeId, with_active_hooks};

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
    let effect = Rc::new(std::cell::Cell::new(Some(effect)));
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
    if should_run && let Some(f) = effect.take() {
        f();
    }
}
