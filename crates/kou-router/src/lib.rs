//! Client-side router for kou-ui.
//!
//! The router owns a history cursor (defaults to in-memory; web / native
//! backends slot in later via the [`History`] trait), matches the current
//! path against a `&'static [Route]` table, and publishes a
//! [`RouterContext`] through `kou_core::provide`. Hooks
//! ([`use_route`], [`use_params`], [`use_navigate`], …) read that context.
//!
//! ```ignore
//! use kou_ui::prelude::*;
//! use kou_router::{routes, link, use_params, Router};
//!
//! fn home() -> Element {
//!     div()
//!         .child(text("home"))
//!         .child(link("/about", text("Go to About")))
//!         .build()
//! }
//!
//! fn about() -> Element {
//!     div()
//!         .child(text("about"))
//!         .child(link("/", text("Back home")))
//!         .build()
//! }
//!
//! fn profile() -> Element {
//!     let params = use_params();
//!     div().child(text(format!(
//!         "user #{}", params.get("id").unwrap_or("?"),
//!     ))).build()
//! }
//!
//! fn app() -> Element {
//!     Router::new(routes![
//!         "/"           => home,
//!         "/about"      => about,
//!         "/users/:id"  => profile,
//!     ])
//!     .initial_path("/")
//!     .build()
//! }
//! ```
//!
//! ## Path patterns
//!
//! * `/literal`     — exact segment match.
//! * `/:name`       — captures one segment into `params["name"]`.
//! * `/*name`       — captures the remainder of the path (zero or more
//!   segments) into `params["name"]`. Bare `*` binds to `params["rest"]`.
//!
//! ## Specificity
//!
//! When several patterns match the same path, the most specific one wins:
//! literal segments beat params, params beat wildcards, longer patterns
//! beat shorter on ties. Routes earlier in the table win pure ties — see
//! [`matcher::specificity`].

#![deny(missing_debug_implementations)]

pub mod context;
pub mod history;
pub mod hooks;
pub mod link;
pub mod matcher;
pub mod router;

pub use context::{HistoryFn, NavigateFn, RouterContext};
pub use history::{History, HistoryAction, MemoryHistory};
pub use hooks::{
    use_back, use_can_back, use_can_forward, use_forward, use_navigate, use_params, use_replace,
    use_route, use_router,
};
pub use link::{link, link_builder, link_styled, nav_link};
pub use matcher::{Params, match_path};
pub use router::{Route, Router};
