//! [`Router`] component — owns the history cursor and publishes a
//! [`RouterContext`] to its subtree.
//!
//! Routes are declared as a `&'static [Route]`: function-pointer views and a
//! `&'static str` pattern keep the table both `Copy` and `const`-constructible
//! through the [`routes!`](crate::routes!) macro. That gives us:
//!
//! 1. The `move ||` closure inside [`Router::build`] is `Copy` (it captures
//!    only `Copy` values), so it satisfies [`kou_core::component`]'s bound
//!    without the user reaching for `Rc`.
//! 2. Two `Router::new(SAME_TABLE)` calls on the same site share a single
//!    component identity — hook state survives navigation, exactly as you'd
//!    expect.
//!
//! The cost is that the route table must live for `'static`. In practice this
//! is a non-issue: routes are app-wide constants. If you need a *dynamic*
//! table at runtime, build the `&[Route]` once into a `Box::leak`-ed slice
//! and pass that — same shape, same guarantees.

use std::rc::Rc;

use kou_core::{Element, component, provide, text};
use kou_hooks::{use_ref, use_state};

use crate::context::{HistoryFn, NavigateFn, RouterContext};
use crate::history::{History, MemoryHistory, canonicalise};
use crate::matcher::{Params, match_first};

/// A single (pattern, view) pair in the route table.
///
/// The view is a plain `fn`, **not** a closure — that's what makes the table
/// `const`-constructible and keeps the [`Router`]'s component identity
/// stable. Per-route data flows through [`use_params`](crate::use_params).
#[derive(Copy, Clone)]
pub struct Route {
    /// URL pattern. See the [`matcher`](crate::matcher) module for syntax.
    pub path: &'static str,
    /// View renderer — called when this route matches.
    pub view: fn() -> Element,
}

impl Route {
    pub const fn new(path: &'static str, view: fn() -> Element) -> Self {
        Self { path, view }
    }
}

impl std::fmt::Debug for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Route").field("path", &self.path).finish()
    }
}

/// Shared mutable backend behind a `Router` instance.
///
/// Lives in a [`use_ref`] slot on the router root, so the same `Rc<RefCell>`
/// flows through every navigation closure. The state machine is simple:
/// `History` owns the cursor + entry stack; the router root re-reads the
/// current path on every render and runs the matcher.
struct RouterState {
    history: Box<dyn History>,
}

impl std::fmt::Debug for RouterState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RouterState")
            .field("history", &self.history)
            .finish()
    }
}

/// Top-level router. Configured through the builder, finalised via
/// [`Router::build`].
///
/// # Component identity is shared across all routers
///
/// Every `Router` builds the *same* closure type in [`Router::build`], so
/// **all** router instances share one component identity. Conditionally
/// swapping two different routers at the same tree position — say
/// `Router::new(AUTH)` ↔ `Router::new(APP)` — makes the reconciler treat
/// them as the same component and *reuse* the old router's hook state
/// (history stack, current path). If you need to switch between distinct
/// routers in place, key them manually (or otherwise change the tree shape)
/// to force a remount.
#[derive(Copy, Clone)]
pub struct Router {
    routes: &'static [Route],
    initial: &'static str,
    not_found: Option<fn() -> Element>,
}

impl Router {
    /// New router seeded with a static route table.
    ///
    /// Build the table with [`routes!`](crate::routes!) or by hand:
    ///
    /// ```ignore
    /// const ROUTES: &[Route] = &[
    ///     Route::new("/", home),
    ///     Route::new("/about", about),
    ///     Route::new("/users/:id", profile),
    /// ];
    /// Router::new(ROUTES).build()
    /// ```
    pub const fn new(routes: &'static [Route]) -> Self {
        Self {
            routes,
            initial: "/",
            not_found: None,
        }
    }

    /// Path the history starts at. Defaults to `"/"`.
    pub const fn initial_path(mut self, p: &'static str) -> Self {
        self.initial = p;
        self
    }

    /// View to render when no route in the table matches.
    pub const fn not_found(mut self, view: fn() -> Element) -> Self {
        self.not_found = Some(view);
        self
    }

    /// Finalise the router into an [`Element`].
    pub fn build(self) -> Element {
        let cfg = self;
        // `cfg` is `Copy`, so this closure is `Copy` too — `component()` is
        // happy. The same closure type is reused across calls, so the
        // reconciler sees a stable `type_id` and preserves hook state.
        component(move || render_root(cfg))
    }
}

impl std::fmt::Debug for Router {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Router")
            .field("routes", &self.routes)
            .field("initial", &self.initial)
            .field("not_found", &self.not_found.is_some())
            .finish()
    }
}

/// The router root's render function.
///
/// 1. Allocate (or reuse) the history backend.
/// 2. Read the current path through `use_state`.
/// 3. Match the path against the route table; pick the best route.
/// 4. Build a fresh `RouterContext` snapshot.
/// 5. `provide(ctx, [matched_view])`.
fn render_root(cfg: Router) -> Element {
    let initial = cfg.initial;
    // `initial` is `&'static str` (`Copy`), so the closure stays
    // `Copy + FnOnce` — `use_state` / `use_ref` invoke the initialiser
    // exactly once on first render and ignore it after. Seed the state with
    // the *canonicalised* path so it agrees with what `MemoryHistory::new`
    // stores — otherwise `use_route()` would report the raw `initial`
    // (e.g. `"about"` or `"/about/"`) until the first navigation.
    let (path_snapshot, set_path) = use_state(|| canonicalise(initial));
    let history_ref = use_ref(|| RouterState {
        history: Box::new(MemoryHistory::new(initial)),
    });

    let path = (*path_snapshot).clone();
    let can_back = history_ref.borrow().history.can_back();
    let can_forward = history_ref.borrow().history.can_forward();

    let navigate: NavigateFn = {
        let set_path = set_path.clone();
        let state = history_ref.clone();
        Rc::new(move |to: &str| {
            let to = to.to_owned();
            state.borrow_mut().history.push(&to);
            set_path.set(state.borrow().history.current().to_owned());
        })
    };
    let replace: NavigateFn = {
        let set_path = set_path.clone();
        let state = history_ref.clone();
        Rc::new(move |to: &str| {
            let to = to.to_owned();
            state.borrow_mut().history.replace(&to);
            set_path.set(state.borrow().history.current().to_owned());
        })
    };
    let back_fn: HistoryFn = {
        let set_path = set_path.clone();
        let state = history_ref.clone();
        Rc::new(move || -> bool {
            let moved = state.borrow_mut().history.back();
            if moved {
                set_path.set(state.borrow().history.current().to_owned());
            }
            moved
        })
    };
    let forward_fn: HistoryFn = {
        let set_path = set_path.clone();
        let state = history_ref.clone();
        Rc::new(move || -> bool {
            let moved = state.borrow_mut().history.forward();
            if moved {
                set_path.set(state.borrow().history.current().to_owned());
            }
            moved
        })
    };

    // Route lookup
    let patterns: Vec<&'static str> = cfg.routes.iter().map(|r| r.path).collect();
    let (matched_idx, params) = match match_first(&patterns, &path) {
        Some((idx, params)) => (Some(idx), params),
        None => (None, Params::default()),
    };

    // We must hand `view` to `component(...)` *before* it runs — otherwise
    // calling it here would invoke `use_route` / `use_navigate` on the
    // router root's scope, where the context isn't published yet. Wrapping
    // each match in `component(view)` defers the call until after `provide`
    // has activated, so the hooks see the freshly-built `RouterContext`.
    let view_element = match matched_idx {
        Some(idx) => component(cfg.routes[idx].view),
        None => match cfg.not_found {
            Some(view) => component(view),
            None => default_not_found(&path),
        },
    };

    let ctx = RouterContext {
        path,
        params,
        matched: matched_idx,
        navigate,
        replace,
        back: back_fn,
        forward: forward_fn,
        can_back,
        can_forward,
    };

    provide(ctx, vec![view_element])
}

fn default_not_found(path: &str) -> Element {
    text(format!("404 — no route matched {path}"))
}

/// Build a `&'static [Route]` literal.
///
/// ```ignore
/// use kou_router::{routes, Router};
///
/// fn home() -> Element { /* … */ }
/// fn about() -> Element { /* … */ }
///
/// Router::new(routes![
///     "/" => home,
///     "/about" => about,
/// ])
/// .build();
/// ```
#[macro_export]
macro_rules! routes {
    ($($path:literal => $view:expr),* $(,)?) => {{
        const __ROUTES: &[$crate::Route] = &[
            $($crate::Route::new($path, $view)),*
        ];
        __ROUTES
    }};
}
