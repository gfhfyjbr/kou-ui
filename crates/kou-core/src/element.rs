//! The user-visible UI declaration: [`Element`].
//!
//! Components return `Element`. The reconciler turns elements into fibers, and
//! fibers into [`Mutation`](kou_renderer::Mutation)s for the host.

use std::any::{Any, TypeId};
use std::fmt;
use std::rc::Rc;

use kou_events::{DomEvent, EventKind};
use kou_renderer::{AttrName, AttrValue, ElementTag, HostId, PropMode};
use kou_style::Style;

use crate::node_ref::NodeRef;

/// Shared, type-erased event callback.
pub type EventCallback = Rc<dyn Fn(&DomEvent<HostId>)>;

/// A boxed event listener.
///
/// Listeners are stored on host elements and re-attached when the renderer
/// applies an `AttachListener` mutation. The reconciler dispatches an
/// incoming event by looking up the fiber for `DomEvent::target()` and
/// invoking the listener that matches the event's kind.
pub struct EventHandler {
    pub(crate) kind: EventKind,
    pub(crate) callback: EventCallback,
    pub(crate) options: kou_renderer::ListenerOptions,
}

impl fmt::Debug for EventHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventHandler")
            .field("kind", &self.kind)
            .field("options", &self.options)
            .finish()
    }
}

impl EventHandler {
    pub fn new<F>(kind: EventKind, callback: F) -> Self
    where
        F: Fn(&DomEvent<HostId>) + 'static,
    {
        Self {
            kind,
            callback: Rc::new(callback),
            options: kou_renderer::ListenerOptions::default(),
        }
    }

    pub fn with_options<F>(
        kind: EventKind,
        options: kou_renderer::ListenerOptions,
        callback: F,
    ) -> Self
    where
        F: Fn(&DomEvent<HostId>) + 'static,
    {
        Self {
            kind,
            callback: Rc::new(callback),
            options,
        }
    }
}

/// Where a [`Portal`](Element::Portal) should mount its children.
#[derive(Clone, Debug)]
pub enum PortalTarget {
    /// Render at the root of the host tree.
    Root,
    /// Render at an element selected by `id="…"`.
    ById(String),
    /// Render at the specified host node directly.
    AtHost(HostId),
}

/// Information about an error caught by an [`ErrorBoundary`](Element::ErrorBoundary).
#[derive(Clone, Debug)]
pub struct ErrorInfo {
    pub message: String,
    pub component_stack: String,
}

/// What components return.
///
/// `Element` is a recursive declaration, not a fiber: it carries no identity
/// across renders — the reconciler matches it against the existing fiber tree
/// by position (or key, in Phase 2).
///
/// `HostElement` and `ComponentElement` are boxed so the enum stays small
/// (24 bytes vs 280); the cost is one allocation per non-text node, which is
/// dominated by the per-render diff and the eventual move to compile-time
/// RSX templates in Phase 5.
pub enum Element {
    Host(Box<HostElement>),
    Component(Box<ComponentElement>),
    Text(String),
    Fragment(Vec<Element>),
    /// A context provider — see [`provide`].
    Context(Box<ContextElement>),

    /// HTML comment node — survives commit as a real host node so it can
    /// be diffed against itself later (currently rendered like a text
    /// node with the marker prefix).
    Comment(String),
    /// Renders `on_true` if `condition()` is `true`, otherwise `on_false`.
    /// Not yet supported by the reconciler — reserved for Phase 3+.
    Conditional {
        condition: Rc<dyn Fn() -> bool>,
        on_true: Box<Element>,
        on_false: Box<Element>,
    },
    /// React-style suspense boundary — not yet supported by the reconciler.
    Suspense {
        fallback: Box<Element>,
        children: Vec<Element>,
    },
    /// React-style error boundary — not yet supported by the reconciler.
    ErrorBoundary {
        fallback: Rc<dyn Fn(&ErrorInfo) -> Element>,
        children: Vec<Element>,
    },
    /// Portal — children render in a sibling subtree pointed to by
    /// `target`. Not yet supported by the reconciler.
    Portal {
        target: PortalTarget,
        children: Vec<Element>,
    },
}

impl fmt::Debug for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Element::Host(h) => f.debug_tuple("Host").field(h).finish(),
            Element::Component(c) => f.debug_tuple("Component").field(c).finish(),
            Element::Text(s) => f.debug_tuple("Text").field(s).finish(),
            Element::Fragment(v) => f.debug_tuple("Fragment").field(v).finish(),
            Element::Context(c) => f.debug_tuple("Context").field(c).finish(),
            Element::Comment(s) => f.debug_tuple("Comment").field(s).finish(),
            Element::Conditional { .. } => f.debug_struct("Conditional").finish_non_exhaustive(),
            Element::Suspense {
                fallback, children, ..
            } => f
                .debug_struct("Suspense")
                .field("fallback", fallback)
                .field("children", children)
                .finish(),
            Element::ErrorBoundary { children, .. } => f
                .debug_struct("ErrorBoundary")
                .field("children", children)
                .finish_non_exhaustive(),
            Element::Portal { target, children } => f
                .debug_struct("Portal")
                .field("target", target)
                .field("children", children)
                .finish(),
        }
    }
}

impl Element {
    /// Convenience constructor used by `text("...")`.
    pub fn text(s: impl Into<String>) -> Self {
        Element::Text(s.into())
    }
}

/// A platform-agnostic element backed by a host node.
#[derive(Debug)]
pub struct HostElement {
    pub tag: ElementTag,
    /// Optional namespace override — used for foreign-object SVG/MathML
    /// subtrees that the runtime can't infer from the tag alone.
    pub namespace: Option<&'static str>,
    pub style: Style,
    /// `(name, value, mode)` — `mode` decides between `setAttribute` and
    /// JS-property assignment for the renderer.
    pub attrs: Vec<(AttrName, AttrValue, PropMode)>,
    pub listeners: Vec<EventHandler>,
    pub children: Vec<Element>,
    pub key: Option<String>,
    /// Imperative handle filled with the freshly-minted [`HostId`] on
    /// mount and cleared on unmount.
    pub node_ref: Option<NodeRef>,
    /// `dangerouslySetInnerHTML` — written through `Mutation::SetInnerHtml`
    /// when present.
    pub inner_html: Option<String>,
    /// Per-property style overrides — emitted as
    /// `Mutation::SetStyleProperty` after the typed [`Style`] block is
    /// committed. Used by [`ElementBuilder::style_prop`] /
    /// [`ElementBuilder::style_var`].
    pub style_overrides: Vec<(&'static str, String)>,
}

/// An invocation of a function component.
///
/// `render` is the actual component function. `type_id` lets the reconciler
/// decide whether two component elements at the same position represent the
/// same component type (cf. React's `oldType === newType` check).
pub struct ComponentElement {
    pub type_id: std::any::TypeId,
    pub debug_name: &'static str,
    pub render: Rc<dyn Fn() -> Element>,
    pub key: Option<String>,
}

impl fmt::Debug for ComponentElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentElement")
            .field("debug_name", &self.debug_name)
            .field("key", &self.key)
            .finish()
    }
}

/// Wrap a `fn() -> Element` as a [`ComponentElement`].
///
/// The function pointer's `TypeId` is used to determine component identity
/// across renders — two component elements with the same `fn` pointer share a
/// fiber (and therefore hook state); two different functions force a remount.
pub fn component<F>(f: F) -> Element
where
    F: Fn() -> Element + 'static + Copy,
{
    Element::Component(Box::new(ComponentElement {
        type_id: TypeId::of::<F>(),
        debug_name: std::any::type_name::<F>(),
        render: Rc::new(f),
        key: None,
    }))
}

// ── Context provider ───────────────────────────────────────────────────────

/// Dynamically-typed, cloneable context value.
///
/// `ContextValue` is implemented automatically for every `T: Clone + 'static`.
/// The framework boxes the trait object so it can travel through generic
/// reconciler code that doesn't know `T`. The static `type_name` is kept
/// alongside the box as a plain `&'static str` (see [`ContextElement`]),
/// which avoids dragging that method into the trait's vtable.
pub trait ContextValue: Any {
    /// Clone the value into a fresh box. Used when the reconciler needs to
    /// hand a snapshot to subscribers without consuming the provider's copy.
    fn clone_box(&self) -> Box<dyn ContextValue>;
    fn as_any(&self) -> &dyn Any;
}

impl<T> ContextValue for T
where
    T: Clone + 'static,
{
    fn clone_box(&self) -> Box<dyn ContextValue> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A context provider — wraps a value of type `T` and makes it visible to
/// every descendant via [`kou_hooks::use_context::<T>()`].
pub struct ContextElement {
    pub type_id: TypeId,
    pub type_name: &'static str,
    pub value: Box<dyn ContextValue>,
    pub children: Vec<Element>,
}

impl fmt::Debug for ContextElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContextElement")
            .field("type_id", &self.type_id)
            .field("type_name", &self.type_name)
            .field("children", &self.children)
            .finish()
    }
}

/// Construct a context provider element.
///
/// ```ignore
/// use kou_ui::prelude::*;
/// provide(MyTheme::Dark, vec![Header().build(), Body().build()])
/// ```
pub fn provide<T>(value: T, children: Vec<Element>) -> Element
where
    T: Clone + 'static,
{
    Element::Context(Box::new(ContextElement {
        type_id: TypeId::of::<T>(),
        type_name: std::any::type_name::<T>(),
        value: Box::new(value),
        children,
    }))
}
