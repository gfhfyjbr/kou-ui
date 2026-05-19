//! Scope state: hook storage + identity for a function component instance.
//!
//! Hooks are indexed by call order — the first `use_state` call inside a
//! component owns slot 0, the second one slot 1, and so on. Re-ordering hooks
//! between renders breaks this invariant; the runtime asserts that the number
//! of hooks observed in a render matches the previous one.

use std::any::Any;

use slotmap::new_key_type;

new_key_type! {
    /// Identifier of a [`ScopeState`] inside the reconciler's secondary map.
    pub struct ScopeId;
}

/// Untyped storage cell for a single hook.
pub struct HookSlot {
    pub value: Box<dyn Any>,
}

impl std::fmt::Debug for HookSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HookSlot").finish_non_exhaustive()
    }
}

/// Per-render mutable hook tape.
#[derive(Default, Debug)]
pub struct HookStorage {
    slots: Vec<HookSlot>,
    /// Number of hooks consumed during the current render — reset before each
    /// render, validated on completion (debug-only by default; the check is
    /// cheap and runs always for now).
    cursor: usize,
}

impl HookStorage {
    pub fn begin_render(&mut self) {
        self.cursor = 0;
    }

    pub fn end_render(&self) -> usize {
        self.cursor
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
        let i = self.cursor;
        if i == self.slots.len() {
            self.slots.push(HookSlot {
                value: Box::new(init()),
            });
        } else if i > self.slots.len() {
            // Unreachable while users honor rules of hooks; gives a clear
            // message instead of a panic deep inside the runtime.
            panic!("hook cursor {} > slots.len() {}", i, self.slots.len());
        }
        self.cursor += 1;
        self.slots[i]
            .value
            .downcast_mut::<T>()
            .expect("hook slot type mismatch — did the hook order change between renders?")
    }

    pub fn get<T: 'static>(&self, index: usize) -> Option<&T> {
        self.slots
            .get(index)
            .and_then(|s| s.value.downcast_ref::<T>())
    }

    pub fn get_mut<T: 'static>(&mut self, index: usize) -> Option<&mut T> {
        self.slots
            .get_mut(index)
            .and_then(|s| s.value.downcast_mut::<T>())
    }

    pub fn get_slot(&self, index: usize) -> Option<&HookSlot> {
        self.slots.get(index)
    }

    pub fn get_slot_mut(&mut self, index: usize) -> Option<&mut HookSlot> {
        self.slots.get_mut(index)
    }
}

/// State for one mounted component instance.
#[derive(Debug, Default)]
pub struct ScopeState {
    pub hooks: HookStorage,
    /// True if this scope has pending state updates that require a re-render.
    pub dirty: bool,
}

impl ScopeState {
    pub fn new() -> Self {
        Self::default()
    }
}
