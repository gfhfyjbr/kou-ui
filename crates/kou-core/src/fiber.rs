//! Fiber: the reconciler's internal node.
//!
//! Each fiber is one of:
//! * **Host**  — backed by a host node (id allocated by the renderer-bound
//!   `Reconciler`); knows its tag, style, attributes and listeners.
//! * **Text**  — backed by a host text node; carries the rendered string.
//! * **Component** — wraps a function component; owns a [`ScopeId`] pointing
//!   into the scope arena where hook state lives. Has no host node — it
//!   passes layout/painting through to its single rendered child.
//! * **Fragment** — purely structural; no host node, no scope.
//!
//! Fibers form a typical first-child / next-sibling tree threaded with parent
//! back-pointers — see Phase-0/1 of `PLAN.md` for the relationship to React.

use std::any::TypeId;

use bitflags::bitflags;
use rustc_hash::FxHashSet;
use slotmap::new_key_type;

use kou_events::EventKind;
use kou_renderer::{AttrName, AttrValue, ElementTag, PropMode};
use kou_style::Style;

use crate::element::ContextValue;
use crate::scope::ScopeId;

new_key_type! {
    /// Identifier of a [`Fiber`] inside [`FiberArena`].
    pub struct FiberId;
}

bitflags! {
    /// Commit-time flags accumulated during the render phase.
    ///
    /// `PLACEMENT` — a new fiber that has to be inserted into its parent host
    /// during commit. `UPDATE` — props/style/text changed. `DELETION` — fiber
    /// is being removed. Subtree flags bubble these up so the commit walker
    /// can skip clean subtrees.
    #[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
    pub struct FiberFlags: u32 {
        const PLACEMENT       = 1 << 0;
        const UPDATE          = 1 << 1;
        const DELETION        = 1 << 2;
        const CONTENT_RESET   = 1 << 3;
        const LISTENERS_DIRTY = 1 << 4;
        const SUBTREE_DIRTY   = 1 << 5;
        /// The owning component panicked on its most recent render. The
        /// renderer keeps the previous output on screen; an explicit
        /// `<ErrorBoundary>` (Phase 4) will catch this flag.
        const DID_ERROR       = 1 << 6;
    }
}

/// Per-variant payload for [`Fiber`].
pub enum FiberKind {
    Host {
        tag: ElementTag,
        /// Boxed so [`FiberKind`] stays small as the public `Style` type
        /// keeps growing (clippy: `large_enum_variant`).
        style: Box<Style>,
        attrs: Vec<(AttrName, AttrValue, PropMode)>,
        /// Distinct event kinds currently bound on this host.
        listener_kinds: Vec<EventKind>,
        /// Cloned per-render so listeners survive into commit and dispatch.
        listeners: Vec<crate::element::EventHandler>,
        /// Optional ref handle — `set_host_id`'d on mount, `clear`'d on
        /// unmount.
        node_ref: Option<crate::node_ref::NodeRef>,
        /// `dangerouslySetInnerHTML` payload from the last render.
        inner_html: Option<String>,
    },
    Text {
        value: String,
    },
    Component {
        scope: ScopeId,
        debug_name: &'static str,
        type_id: TypeId,
        render: std::rc::Rc<dyn Fn() -> crate::element::Element>,
    },
    Fragment,
    Context {
        type_id: TypeId,
        type_name: &'static str,
        value: Box<dyn ContextValue>,
        subscribers: FxHashSet<ScopeId>,
    },
}

impl std::fmt::Debug for FiberKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FiberKind::Host {
                tag,
                listener_kinds,
                ..
            } => f
                .debug_struct("Host")
                .field("tag", tag)
                .field("listener_kinds", listener_kinds)
                .finish_non_exhaustive(),
            FiberKind::Text { value } => f.debug_struct("Text").field("value", value).finish(),
            FiberKind::Component {
                scope, debug_name, ..
            } => f
                .debug_struct("Component")
                .field("scope", scope)
                .field("debug_name", debug_name)
                .finish_non_exhaustive(),
            FiberKind::Fragment => f.write_str("Fragment"),
            FiberKind::Context {
                type_id,
                type_name,
                subscribers,
                ..
            } => f
                .debug_struct("Context")
                .field("type_id", type_id)
                .field("type_name", type_name)
                .field("subscribers", &subscribers.len())
                .finish_non_exhaustive(),
        }
    }
}

/// One reconciler node.
#[derive(Debug)]
pub struct Fiber {
    pub kind: FiberKind,
    pub key: Option<String>,
    pub flags: FiberFlags,

    pub parent: Option<FiberId>,
    pub first_child: Option<FiberId>,
    pub next_sibling: Option<FiberId>,

    /// Host-node id assigned by the [`Reconciler`](crate::Reconciler) on mount
    /// (for `Host` and `Text` fibers; `None` for Components and Fragments).
    pub host_id: Option<u64>,
}

impl Fiber {
    pub fn new(kind: FiberKind, key: Option<String>) -> Self {
        Self {
            kind,
            key,
            flags: FiberFlags::empty(),
            parent: None,
            first_child: None,
            next_sibling: None,
            host_id: None,
        }
    }
}

/// Arena owning all live fibers.
#[derive(Debug, Default)]
pub struct FiberArena {
    fibers: slotmap::SlotMap<FiberId, Fiber>,
}

impl FiberArena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, fiber: Fiber) -> FiberId {
        self.fibers.insert(fiber)
    }

    pub fn remove(&mut self, id: FiberId) -> Option<Fiber> {
        self.fibers.remove(id)
    }

    pub fn get(&self, id: FiberId) -> Option<&Fiber> {
        self.fibers.get(id)
    }

    pub fn get_mut(&mut self, id: FiberId) -> Option<&mut Fiber> {
        self.fibers.get_mut(id)
    }

    pub fn len(&self) -> usize {
        self.fibers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fibers.is_empty()
    }

    /// Iterate children of `parent` via the first-child / next-sibling linked
    /// list (read-only).
    pub fn children(&self, parent: FiberId) -> ChildrenIter<'_> {
        let next = self.fibers.get(parent).and_then(|f| f.first_child);
        ChildrenIter { arena: self, next }
    }
}

impl std::ops::Index<FiberId> for FiberArena {
    type Output = Fiber;
    fn index(&self, id: FiberId) -> &Fiber {
        &self.fibers[id]
    }
}

impl std::ops::IndexMut<FiberId> for FiberArena {
    fn index_mut(&mut self, id: FiberId) -> &mut Fiber {
        &mut self.fibers[id]
    }
}

#[derive(Debug)]
pub struct ChildrenIter<'a> {
    arena: &'a FiberArena,
    next: Option<FiberId>,
}

impl Iterator for ChildrenIter<'_> {
    type Item = FiberId;
    fn next(&mut self) -> Option<FiberId> {
        let id = self.next?;
        self.next = self.arena.fibers.get(id).and_then(|f| f.next_sibling);
        Some(id)
    }
}
