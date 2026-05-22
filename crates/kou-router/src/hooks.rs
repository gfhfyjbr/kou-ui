//! Hooks built on top of [`RouterContext`].
//!
//! Every hook here is a thin wrapper around
//! [`kou_hooks::use_context::<RouterContext>()`] — that's where the
//! subscription happens; the hook layer only repackages the snapshot for
//! ergonomics.

use kou_hooks::use_context;

use crate::context::{HistoryFn, NavigateFn, RouterContext};
use crate::matcher::Params;

/// Borrow the current [`RouterContext`].
///
/// Returns `None` when called outside a [`Router`](crate::Router) — let the
/// caller decide whether that's a panic or a graceful fallback.
pub fn use_router() -> Option<RouterContext> {
    use_context::<RouterContext>()
}

/// Current path.
///
/// Panics with a helpful message if no `Router` is mounted higher up — the
/// most common reason `use_route` returns `None` is forgetting the provider,
/// and a silent empty string would mask the bug.
pub fn use_route() -> String {
    expect_router("use_route").path
}

/// Captured params from the matched route. Returns an empty [`Params`] when
/// nothing matched (`404`) or no router is mounted.
pub fn use_params() -> Params {
    use_router().map(|c| c.params).unwrap_or_default()
}

/// Imperative navigation callback. Cloned out of the context so handlers can
/// capture it without borrowing the surrounding render scope.
pub fn use_navigate() -> NavigateFn {
    expect_router("use_navigate").navigate
}

/// `replace(to)` analogue — see [`History::replace`](crate::history::History::replace).
pub fn use_replace() -> NavigateFn {
    expect_router("use_replace").replace
}

/// `back()` button handler — returns `true` if a step was actually taken.
pub fn use_back() -> HistoryFn {
    expect_router("use_back").back
}

/// `forward()` button handler.
pub fn use_forward() -> HistoryFn {
    expect_router("use_forward").forward
}

/// Whether `back()` would move the cursor.
pub fn use_can_back() -> bool {
    use_router().map(|c| c.can_back).unwrap_or(false)
}

/// Whether `forward()` would move the cursor.
pub fn use_can_forward() -> bool {
    use_router().map(|c| c.can_forward).unwrap_or(false)
}

fn expect_router(hook: &str) -> RouterContext {
    use_router().unwrap_or_else(|| {
        panic!(
            "{hook} called outside <Router> — wrap the subtree in `Router::new(...).build()`",
        )
    })
}
