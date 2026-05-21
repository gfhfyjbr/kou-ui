//! Renderer interface — the single point of unification between `kou-core`
//! and any host (TUI, Web, Native).
//!
//! Host node identity is a flat [`HostId`] (a `u64`) minted by the
//! reconciler. Each renderer keeps a private `FxHashMap<HostId, NativeNode>`
//! and resolves ids on every mutation.
//!
//! The public API is split across small modules — [`tag`], [`attr`],
//! [`value`], [`mutation`], [`renderer`], [`svg`] — but every symbol the
//! framework needs is re-exported from the crate root so downstream code
//! can keep writing `use kou_renderer::{ElementTag, Mutation, …}`.

#![deny(missing_debug_implementations)]

pub mod attr;
pub mod event_converter;
pub mod mutation;
pub mod renderer;
pub mod svg;
pub mod tag;
pub mod value;

pub use kou_events;
pub use kou_style;

pub use attr::{AttrName, PropMode};
pub use mutation::{ListenerOptions, Mutation, RefId};
pub use renderer::{
    EventSink, HostNodeId, Platform, Rect, Renderer, ScrollAlign, ScrollBehavior,
    ScrollIntoViewOptions, ValidityState,
};
pub use svg::{MATHML_NS, SVG_NS, XLINK_NS};
pub use tag::{ContentCategory, ElementTag};
pub use value::{AttrValue, ErasedValue};

/// Reconciler-minted identifier of a host node.
///
/// Always allocated by `kou_core::Reconciler` and never by the renderer;
/// the renderer just maps it to its own native representation.
pub type HostId = u64;

/// The reserved id of the root node passed to [`Renderer::set_root`].
pub const ROOT_ID: HostId = 0;
