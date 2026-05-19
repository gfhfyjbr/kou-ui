//! Renderer interface — the single point of unification between `kou-core`
//! and any host (TUI, Web, Native).
//!
//! Host node identity is a flat [`HostId`] (a `u64`) minted by the
//! reconciler. Each renderer keeps a private `FxHashMap<HostId, NativeNode>`
//! and resolves ids on every mutation.

#![deny(missing_debug_implementations)]

use kou_events::{DomEvent, EventKind};
use kou_style::Style;

pub use kou_events;
pub use kou_style;

/// Reconciler-minted identifier of a host node.
///
/// Always allocated by `kou_core::Reconciler` and never by the renderer; the
/// renderer just maps it to its own native representation.
pub type HostId = u64;

/// The reserved id of the root node passed to [`Renderer::set_root`].
pub const ROOT_ID: HostId = 0;

/// Tag of a host element — the platform decides how to materialize it.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum ElementTag {
    Div,
    Span,
    Button,
    Input,
    Text,
    Fragment,
    Other(&'static str),
}

/// Named attribute (subset of HTML + framework-defined names).
#[derive(Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum AttrName {
    Id,
    Class,
    Title,
    Value,
    Placeholder,
    Disabled,
    Checked,
    Other(&'static str),
}

/// Typed attribute payload.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum AttrValue {
    Str(String),
    Bool(bool),
    Int(i64),
    Float(f64),
}

impl From<&str> for AttrValue {
    fn from(s: &str) -> Self {
        AttrValue::Str(s.to_owned())
    }
}

impl From<String> for AttrValue {
    fn from(s: String) -> Self {
        AttrValue::Str(s)
    }
}

impl From<bool> for AttrValue {
    fn from(b: bool) -> Self {
        AttrValue::Bool(b)
    }
}

/// Atomic operations the core produces during commit phase.
#[derive(Clone, Debug)]
pub enum Mutation {
    CreateElement {
        id: HostId,
        tag: ElementTag,
    },
    CreateText {
        id: HostId,
        text: String,
    },
    RemoveNode {
        id: HostId,
    },

    SetAttribute {
        id: HostId,
        name: AttrName,
        value: AttrValue,
    },
    RemoveAttribute {
        id: HostId,
        name: AttrName,
    },
    SetText {
        id: HostId,
        text: String,
    },
    SetStyle {
        id: HostId,
        style: Style,
    },

    AppendChild {
        parent: HostId,
        child: HostId,
    },
    InsertBefore {
        parent: HostId,
        new_child: HostId,
        anchor: HostId,
    },
    RemoveChild {
        parent: HostId,
        child: HostId,
    },

    AttachListener {
        id: HostId,
        kind: EventKind,
    },
    DetachListener {
        id: HostId,
        kind: EventKind,
    },
}

/// The renderer trait — implemented once per platform.
pub trait Renderer: 'static {
    /// Tell the renderer about the id reserved for its root node.
    ///
    /// Called once by the reconciler before any mutations.
    fn set_root(&mut self, root: HostId);

    /// Apply a batch of mutations to the host tree.
    fn apply_mutations(&mut self, mutations: &[Mutation]);

    /// Drain pending host events.
    fn poll_events(&mut self, sink: &mut dyn EventSink);
}

/// Sink the renderer pushes synthesized events into.
pub trait EventSink {
    fn push(&mut self, event: DomEvent<HostId>);
}

impl EventSink for Vec<DomEvent<HostId>> {
    fn push(&mut self, event: DomEvent<HostId>) {
        Vec::push(self, event);
    }
}
