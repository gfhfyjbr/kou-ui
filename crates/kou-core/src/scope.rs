//! Scope state: hook storage + identity for a function component instance.
//!
//! Hooks are indexed by call order — the first `use_state` call inside a
//! component owns slot 0, the second one slot 1, and so on. Re-ordering hooks
//! between renders breaks this invariant. To catch violations early the
//! storage records each slot's [`TypeId`] on first render and asserts that
//! every subsequent render produces the same type at the same index.

use std::any::{Any, TypeId};

use rustc_hash::FxHashSet;
use slotmap::new_key_type;

use crate::fiber::FiberId;

new_key_type! {
    /// Identifier of a [`ScopeState`] inside the reconciler's secondary map.
    pub struct ScopeId;
}

/// Untyped storage cell for a single hook.
pub struct HookSlot {
    pub value: Box<dyn Any>,
    pub type_id: TypeId,
    pub type_name: &'static str,
}

impl std::fmt::Debug for HookSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HookSlot")
            .field("type_name", &self.type_name)
            .finish_non_exhaustive()
    }
}

/// Per-render mutable hook tape.
#[derive(Default, Debug)]
pub struct HookStorage {
    slots: Vec<HookSlot>,
    /// Number of hooks consumed during the current render — reset before each
    /// render, validated on completion (the check is cheap and runs in all
    /// build profiles).
    cursor: usize,
    /// Number of hooks observed during the previous completed render. `None`
    /// on the very first render of the owning component.
    last_count: Option<usize>,
}

impl HookStorage {
    pub fn begin_render(&mut self) {
        self.cursor = 0;
    }

    /// Finalize the current render. Panics if the hook count differs from
    /// the previous render — that always means the component took a
    /// different code path through its hook calls.
    pub fn end_render(&mut self) -> usize {
        let count = self.cursor;
        if let Some(previous) = self.last_count {
            assert_eq!(
                previous, count,
                "rules of hooks violation: previous render used {previous} hooks, current used {count}"
            );
        }
        self.last_count = Some(count);
        count
    }

    /// Finalize a render that panicked partway through its hook calls.
    ///
    /// The cursor holds a partial count that says nothing about the
    /// component's hook order, so it must neither be validated against nor
    /// recorded as `last_count` — otherwise the *next* (successful) render
    /// would trip the rules-of-hooks assert and turn one recoverable panic
    /// into a crash.
    pub fn end_render_aborted(&mut self) {
        self.cursor = 0;
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Get or insert a hook slot at the current cursor and advance.
    pub fn next<T, F>(&mut self, init: F) -> &mut T
    where
        T: 'static,
        F: FnOnce() -> T,
    {
        let index = self.cursor;
        let new_type = TypeId::of::<T>();
        let new_type_name = std::any::type_name::<T>();

        if index == self.slots.len() {
            self.slots.push(HookSlot {
                value: Box::new(init()),
                type_id: new_type,
                type_name: new_type_name,
            });
        } else if index > self.slots.len() {
            // Unreachable while users honor rules of hooks; gives a clear
            // message instead of a panic deep inside the runtime.
            panic!("hook cursor {} > slots.len() {}", index, self.slots.len());
        } else {
            let slot = &self.slots[index];
            assert!(
                slot.type_id == new_type,
                "rules of hooks violation at slot #{index}: previous render produced `{}`, current render produced `{}` — did you call a hook conditionally?",
                slot.type_name,
                new_type_name,
            );
        }
        self.cursor += 1;
        self.slots[index]
            .value
            .downcast_mut::<T>()
            .expect("hook slot type mismatch — did the hook order change between renders?")
    }

    pub fn get<T>(&self, index: usize) -> Option<&T>
    where
        T: 'static,
    {
        self.slots
            .get(index)
            .and_then(|slot| slot.value.downcast_ref::<T>())
    }

    pub fn get_mut<T>(&mut self, index: usize) -> Option<&mut T>
    where
        T: 'static,
    {
        self.slots
            .get_mut(index)
            .and_then(|slot| slot.value.downcast_mut::<T>())
    }

    pub fn get_slot(&self, index: usize) -> Option<&HookSlot> {
        self.slots.get(index)
    }

    pub fn get_slot_mut(&mut self, index: usize) -> Option<&mut HookSlot> {
        self.slots.get_mut(index)
    }
}

/// State for one mounted component instance.
///
/// "Dirty" status lives in [`Runtime::pending_lanes`](crate::Runtime) — a
/// scope is dirty iff it has a non-empty entry there. Keeping the lane
/// bookkeeping out of `ScopeState` lets the scheduler reason about the whole
/// dirty set in one borrow.
#[derive(Debug, Default)]
pub struct ScopeState {
    pub hooks: HookStorage,
    /// Context provider fibers that this scope is currently subscribed to.
    /// Refreshed before every render of the owning component.
    pub subscribed_providers: FxHashSet<FiberId>,
}

impl ScopeState {
    pub fn new() -> Self {
        Self::default()
    }
}
