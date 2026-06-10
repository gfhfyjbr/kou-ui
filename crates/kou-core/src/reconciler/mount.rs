//! Initial-mount path: walk an [`Element`] tree, create fibers and emit the
//! mutations that materialize the host nodes for the first time.

use std::rc::Rc;

use kou_events::EventKind;
use kou_renderer::{HostId, Mutation, PropMode, Renderer};
use rustc_hash::FxHashSet;

use crate::element::{ComponentElement, ContextElement, Element, HostElement};
use crate::fiber::{Fiber, FiberFlags, FiberId, FiberKind};
use crate::runtime::{ActiveRender, panic_message, with_active_render};
use crate::scope::{ScopeId, ScopeState};

use super::Reconciler;

/// How to attach the freshly-mounted subtree's top-level host node(s) to the
/// parent host node.
///
/// `Append` (the default) emits `Mutation::AppendChild { parent, child }`
/// for each new host. `Before(anchor)` emits
/// `Mutation::InsertBefore { parent, new_child, anchor }` instead — used
/// whenever the subtree must land at a specific position (mid-list
/// replacement, mounts under a fragment/component that has host siblings
/// after it). `Skip` leaves attachment to the caller — used by the keyed
/// diff, which places every target explicitly afterwards.
///
/// Fragments, components and context providers have no host node of their
/// own, so they forward the strategy to every child — inserting several
/// children before the same anchor preserves their relative order.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(super) enum Attach {
    Append,
    Before(HostId),
    Skip,
}

impl<R> Reconciler<R>
where
    R: Renderer,
{
    /// Translate `element` into a fiber subtree and emit mutations to attach
    /// it under `parent_host`. Returns the id of the freshly created root
    /// fiber of the subtree.
    pub(crate) fn create_and_commit(
        &mut self,
        element: Element,
        parent_fiber: Option<FiberId>,
        parent_host: HostId,
    ) -> FiberId {
        self.create_subtree(element, parent_fiber, parent_host, Attach::Append)
    }

    /// Same as [`create_and_commit`](Self::create_and_commit) but exposes the
    /// `attach` strategy. `Attach::Skip` leaves the top-level
    /// `AppendChild` to the caller (needed by the keyed diff).
    pub(super) fn create_subtree(
        &mut self,
        element: Element,
        parent_fiber: Option<FiberId>,
        parent_host: HostId,
        attach: Attach,
    ) -> FiberId {
        match element {
            Element::Host(boxed) => self.mount_host(*boxed, parent_fiber, parent_host, attach),
            Element::Text(value) => self.mount_text(value, parent_fiber, parent_host, attach),
            Element::Component(boxed) => {
                self.mount_component(*boxed, parent_fiber, parent_host, attach)
            }
            Element::Fragment(children) => {
                self.mount_fragment(children, parent_fiber, parent_host, attach)
            }
            Element::Context(boxed) => self.mount_context(*boxed, parent_fiber, parent_host, attach),
            // Comments materialise as text nodes with a marker prefix; the
            // host doesn't distinguish them yet.
            Element::Comment(text) => {
                let value = format!("<!--{text}-->");
                self.mount_text(value, parent_fiber, parent_host, attach)
            }
            Element::Conditional { .. } => {
                unimplemented!("Element::Conditional is not yet supported by the reconciler")
            }
            Element::Suspense { .. } => {
                unimplemented!("Element::Suspense is not yet supported by the reconciler")
            }
            Element::ErrorBoundary { .. } => {
                unimplemented!("Element::ErrorBoundary is not yet supported by the reconciler")
            }
            Element::Portal { .. } => {
                unimplemented!("Element::Portal is not yet supported by the reconciler")
            }
        }
    }

    fn mount_host(
        &mut self,
        element: HostElement,
        parent_fiber: Option<FiberId>,
        parent_host: HostId,
        attach: Attach,
    ) -> FiberId {
        let HostElement {
            tag,
            namespace,
            style,
            attrs,
            listeners,
            children,
            key,
            node_ref,
            inner_html,
            style_overrides,
        } = element;
        let host = self.fresh_host_id();
        let listener_kinds: Vec<EventKind> =
            listeners.iter().map(|listener| listener.kind).collect();
        // Tag-driven namespace (SVG/MathML) takes precedence; the explicit
        // override only matters when the tag itself doesn't carry one.
        let ns = tag.namespace().or(namespace);

        self.push_mutation(Mutation::CreateElement {
            id: host,
            tag,
            namespace: ns,
        });
        self.push_mutation(Mutation::SetStyle {
            id: host,
            style: Box::new(style.clone()),
        });
        for (name, value) in &style_overrides {
            self.push_mutation(Mutation::SetStyleProperty {
                id: host,
                name,
                value: value.clone(),
            });
        }
        for (name, value, mode) in &attrs {
            match *mode {
                PropMode::Property | PropMode::PropertyVolatile => {
                    self.push_mutation(Mutation::SetProperty {
                        id: host,
                        name: *name,
                        value: value.clone(),
                    });
                }
                _ => {
                    self.push_mutation(Mutation::SetAttribute {
                        id: host,
                        name: *name,
                        value: value.clone(),
                    });
                }
            }
        }
        if let Some(html) = &inner_html {
            self.push_mutation(Mutation::SetInnerHtml {
                id: host,
                html: html.clone(),
            });
        }
        for (kind, options) in listeners
            .iter()
            .map(|listener| (listener.kind, listener.options))
        {
            self.push_mutation(Mutation::AttachListener {
                id: host,
                kind,
                options,
            });
        }
        match attach {
            Attach::Append => self.push_mutation(Mutation::AppendChild {
                parent: parent_host,
                child: host,
            }),
            Attach::Before(anchor) => self.push_mutation(Mutation::InsertBefore {
                parent: parent_host,
                new_child: host,
                anchor,
            }),
            Attach::Skip => {}
        }

        if let Some(ref node_ref) = node_ref {
            node_ref.set_host_id(host);
        }

        let _ = style_overrides; // already emitted as mutations above
        let mut fiber = Fiber::new(
            FiberKind::Host {
                tag,
                style: Box::new(style),
                attrs,
                listener_kinds,
                listeners,
                node_ref,
                inner_html,
            },
            key,
        );
        fiber.host_id = Some(host);
        fiber.parent = parent_fiber;
        let id = self.arena.insert(fiber);
        self.flag_and_bubble(id, FiberFlags::PLACEMENT);

        let mut child_ids = Vec::with_capacity(children.len());
        for child in children {
            child_ids.push(self.create_and_commit(child, Some(id), host));
        }
        self.link_children(id, &child_ids);
        id
    }

    fn mount_text(
        &mut self,
        value: String,
        parent_fiber: Option<FiberId>,
        parent_host: HostId,
        attach: Attach,
    ) -> FiberId {
        let host = self.fresh_host_id();
        self.push_mutation(Mutation::CreateText {
            id: host,
            text: value.clone(),
        });
        match attach {
            Attach::Append => self.push_mutation(Mutation::AppendChild {
                parent: parent_host,
                child: host,
            }),
            Attach::Before(anchor) => self.push_mutation(Mutation::InsertBefore {
                parent: parent_host,
                new_child: host,
                anchor,
            }),
            Attach::Skip => {}
        }
        let mut fiber = Fiber::new(FiberKind::Text { value }, None);
        fiber.host_id = Some(host);
        fiber.parent = parent_fiber;
        let id = self.arena.insert(fiber);
        self.flag_and_bubble(id, FiberFlags::PLACEMENT);
        id
    }

    fn mount_component(
        &mut self,
        element: ComponentElement,
        parent_fiber: Option<FiberId>,
        parent_host: HostId,
        attach: Attach,
    ) -> FiberId {
        let ComponentElement {
            type_id,
            debug_name,
            render,
            key,
        } = element;
        let scope = {
            let mut runtime = self.runtime.inner.borrow_mut();
            runtime.scopes.insert(ScopeState::new())
        };
        let mut fiber = Fiber::new(
            FiberKind::Component {
                scope,
                debug_name,
                type_id,
                render: render.clone(),
            },
            key,
        );
        fiber.parent = parent_fiber;
        let id = self.arena.insert(fiber);

        // A first render has no previous output to preserve — a panicking
        // component mounts as an empty fragment.
        let rendered = self
            .run_component_for(id, scope, &render)
            .unwrap_or_else(|| Element::Fragment(Vec::new()));
        let child_id = self.create_subtree(rendered, Some(id), parent_host, attach);
        self.link_children(id, &[child_id]);
        id
    }

    fn mount_fragment(
        &mut self,
        children: Vec<Element>,
        parent_fiber: Option<FiberId>,
        parent_host: HostId,
        attach: Attach,
    ) -> FiberId {
        let mut fiber = Fiber::new(FiberKind::Fragment, None);
        fiber.parent = parent_fiber;
        let id = self.arena.insert(fiber);
        let mut child_ids = Vec::with_capacity(children.len());
        for child in children {
            child_ids.push(self.create_subtree(child, Some(id), parent_host, attach));
        }
        self.link_children(id, &child_ids);
        id
    }

    fn mount_context(
        &mut self,
        element: ContextElement,
        parent_fiber: Option<FiberId>,
        parent_host: HostId,
        attach: Attach,
    ) -> FiberId {
        let ContextElement {
            type_id,
            type_name,
            value,
            children,
        } = element;
        let mut fiber = Fiber::new(
            FiberKind::Context {
                type_id,
                type_name,
                value,
                subscribers: FxHashSet::default(),
            },
            None,
        );
        fiber.parent = parent_fiber;
        let id = self.arena.insert(fiber);
        let mut child_ids = Vec::with_capacity(children.len());
        for child in children {
            child_ids.push(self.create_subtree(child, Some(id), parent_host, attach));
        }
        self.link_children(id, &child_ids);
        id
    }

    /// Install a fresh hook cursor for `scope` and invoke `render_fn` under
    /// the active-render thread-local.
    ///
    /// A render panic is caught and logged, the fiber is tagged with
    /// [`FiberFlags::DID_ERROR`] for later `<ErrorBoundary>` handling
    /// (Phase 4), and `None` is returned. Callers decide what that means:
    /// a re-render keeps the previous subtree on screen, an initial mount
    /// falls back to an empty fragment.
    pub(crate) fn run_component_for(
        &mut self,
        fiber_id: FiberId,
        scope: ScopeId,
        render_fn: &Rc<dyn Fn() -> Element>,
    ) -> Option<Element> {
        self.prepare_contexts_for_fiber(fiber_id);
        self.unsubscribe_scope_from_providers(scope);
        {
            let mut runtime = self.runtime.inner.borrow_mut();
            runtime
                .scopes
                .get_mut(scope)
                .expect("scope present")
                .hooks
                .begin_render();
        }
        let context = ActiveRender {
            scope,
            runtime: self.runtime.clone(),
        };
        let render = render_fn.clone();
        let outcome = with_active_render(context, move || render());
        {
            let mut runtime = self.runtime.inner.borrow_mut();
            let hooks = &mut runtime
                .scopes
                .get_mut(scope)
                .expect("scope present")
                .hooks;
            // A panicked render leaves a partial hook count behind —
            // validating or recording it would turn the recoverable panic
            // into a rules-of-hooks crash on the next render.
            if outcome.is_ok() {
                hooks.end_render();
            } else {
                hooks.end_render_aborted();
            }
        }
        self.flush_pending_subscriptions();

        match outcome {
            Ok(element) => {
                self.arena[fiber_id].flags.remove(FiberFlags::DID_ERROR);
                Some(element)
            }
            Err(payload) => {
                let debug_name = match &self.arena[fiber_id].kind {
                    FiberKind::Component { debug_name, .. } => *debug_name,
                    _ => "<non-component fiber>",
                };
                let message = panic_message(&*payload);
                eprintln!("kou-ui: component `{debug_name}` panicked: {message}");
                self.flag_and_bubble(fiber_id, FiberFlags::DID_ERROR);
                None
            }
        }
    }
}
