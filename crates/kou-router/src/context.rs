//! [`RouterContext`] — the snapshot that flows through `kou_core::provide`.
//!
//! A fresh `RouterContext` is published on every render of the router root.
//! Consumers (`use_route`, `use_navigate`, `link`, …) read it through
//! [`kou_hooks::use_context`] — that subscribes them to the provider so
//! navigation re-renders propagate naturally.

use std::fmt;
use std::rc::Rc;

use crate::matcher::Params;

/// Borrow-free navigation callback. Cloning is cheap; the same `Rc` flows
/// through every consumer hook.
pub type NavigateFn = Rc<dyn Fn(&str)>;

/// Equivalent of `NavigateFn` for parameterless actions (back, forward).
pub type HistoryFn = Rc<dyn Fn() -> bool>;

/// Snapshot of router state seen by descendants of [`Router`](crate::Router).
///
/// Snapshot, not handle — every render of the router root rebuilds it, so
/// `path`, `params`, `can_back`, `can_forward` are always coherent. The
/// callbacks (`navigate`, `back`, `forward`, `replace`) close over the
/// long-lived [`Setter`](kou_hooks::Setter) and history `Ref`, so they
/// survive between renders unchanged — cheap to capture in event handlers.
#[derive(Clone)]
pub struct RouterContext {
    /// Current canonical path (always starts with `/`).
    pub path: String,
    /// Captured params from the matched route — empty for "no match".
    pub params: Params,
    /// `Some(index)` if a route in the [`Router`](crate::Router)'s table
    /// matched, `None` for the not-found case.
    pub matched: Option<usize>,
    /// Push a new entry onto the history stack and rerender.
    pub navigate: NavigateFn,
    /// Rewrite the current entry in place without growing the stack.
    pub replace: NavigateFn,
    /// `back()` — returns `true` if a step was actually taken.
    pub back: HistoryFn,
    /// `forward()` — returns `true` if a step was actually taken.
    pub forward: HistoryFn,
    /// Whether `back()` would do anything.
    pub can_back: bool,
    /// Whether `forward()` would do anything.
    pub can_forward: bool,
}

impl fmt::Debug for RouterContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RouterContext")
            .field("path", &self.path)
            .field("params", &self.params)
            .field("matched", &self.matched)
            .field("can_back", &self.can_back)
            .field("can_forward", &self.can_forward)
            .finish_non_exhaustive()
    }
}
