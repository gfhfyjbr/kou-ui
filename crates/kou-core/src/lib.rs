//! kou-core — the framework brain.
//!
//! Owns the fiber tree, hook storage, scopes, reconciler and commit pipeline.
//! Renderers consume the [`Mutation`](kou_renderer::Mutation)s produced here;
//! hooks talk to the active runtime through this crate's `runtime` module.

#![deny(missing_debug_implementations)]

mod builder;
mod commit;
mod element;
mod fiber;
mod noop;
mod reconciler;
mod runtime;
mod scope;

pub use builder::{ElementBuilder, IntoElement, button, div, input, span, text};
pub use commit::commit;
pub use element::{
    ContextElement, ContextValue, Element, EventHandler, HostElement, component, provide,
};
pub use fiber::{Fiber, FiberArena, FiberFlags, FiberId, FiberKind};
pub use noop::NoOpRenderer;
pub use reconciler::Reconciler;
pub use runtime::{
    ActiveRender, ContextEntry, PendingUpdate, Runtime, RuntimeHandle, UpdateFn,
    panic_message, with_active_hooks, with_active_render, with_active_render_data,
};
pub use scope::{HookSlot, HookStorage, ScopeId, ScopeState};

// Re-export the contract for downstream users.
pub use kou_events;
pub use kou_renderer;
pub use kou_style;
