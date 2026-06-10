//! Update path: re-run a dirty component, diff its returned element against
//! the existing fiber subtree, emit the resulting mutations.

use kou_renderer::{HostId, Mutation, Renderer};

use crate::element::{ComponentElement, ContextElement, Element, HostElement};
use crate::fiber::{FiberFlags, FiberId, FiberKind};
use crate::scope::ScopeId;

use super::Reconciler;
use super::mount::Attach;

impl<R> Reconciler<R>
where
    R: Renderer,
{
    /// Re-run the component at `fiber_id` and reconcile its single child.
    ///
    /// If the render panics the previous subtree is left untouched — the
    /// renderer keeps the last good output on screen and descendant state
    /// survives until a later render succeeds.
    pub(crate) fn rerender_component(&mut self, fiber_id: FiberId) {
        let (scope, render_fn) = match &self.arena[fiber_id].kind {
            FiberKind::Component { scope, render, .. } => (*scope, render.clone()),
            _ => return,
        };
        let Some(element) = self.run_component_for(fiber_id, scope, &render_fn) else {
            return;
        };
        self.reconcile_children(fiber_id, vec![element]);
    }

    /// Diff `new_children` against the existing children of `parent`.
    ///
    /// Dispatches to the keyed path when every new child carries a `key`
    /// *and* resolves to an addressable host node (see
    /// [`super::diff_keyed::can_use_keyed`]); otherwise uses the
    /// position-based front-to-front strategy.
    pub(crate) fn reconcile_children(&mut self, parent: FiberId, new_children: Vec<Element>) {
        if super::diff_keyed::can_use_keyed(&new_children) {
            super::diff_keyed::reconcile_keyed(self, parent, new_children);
        } else {
            super::diff_unkeyed::reconcile_unkeyed(self, parent, new_children);
        }
    }

    /// If `old` and `new_el` share the same fiber kind/tag, update in place;
    /// otherwise unmount the old subtree and create a new one.
    pub(crate) fn update_or_replace(
        &mut self,
        old_id: FiberId,
        new_el: Element,
        parent: Option<FiberId>,
        parent_host: HostId,
    ) -> FiberId {
        if !Self::same_kind(&self.arena[old_id].kind, &new_el) {
            // The replacement must take the old child's position, not the
            // end of the host parent's child list — find the first host
            // node after `old_id` (while its sibling links are intact) and
            // insert before it.
            let anchor = self.host_sibling_after(old_id);
            self.unmount(old_id);
            let attach = match anchor {
                Some(anchor) => Attach::Before(anchor),
                None => Attach::Append,
            };
            return self.create_subtree(new_el, parent, parent_host, attach);
        }

        match new_el {
            Element::Host(boxed) => self.update_host_fiber(old_id, *boxed),
            Element::Text(value) => self.update_text_fiber(old_id, value),
            Element::Component(boxed) => self.update_component_fiber(old_id, *boxed),
            Element::Fragment(children) => self.update_fragment_fiber(old_id, children),
            Element::Context(boxed) => self.update_context_fiber(old_id, *boxed),
            // Comments behave like text nodes with a marker prefix at the
            // host level — re-use the text update path.
            Element::Comment(text) => self.update_text_fiber(old_id, format!("<!--{text}-->")),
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

    fn update_host_fiber(&mut self, old_id: FiberId, element: HostElement) -> FiberId {
        let HostElement {
            tag: _,
            namespace: _,
            style,
            attrs,
            listeners,
            children,
            key,
            node_ref,
            inner_html,
            // `style_overrides` is set only on mount today — the reconciler
            // hasn't grown a per-property style diff yet. Phase 2+.
            style_overrides: _,
        } = element;
        let listener_kinds = listeners.iter().map(|listener| listener.kind).collect();
        self.update_host(
            old_id,
            style,
            attrs,
            listeners,
            listener_kinds,
            key,
            node_ref,
            inner_html,
        );
        self.reconcile_children(old_id, children);
        old_id
    }

    fn update_text_fiber(&mut self, old_id: FiberId, value: String) -> FiberId {
        let mut changed = false;
        if let FiberKind::Text { value: stored } = &mut self.arena[old_id].kind
            && *stored != value
        {
            *stored = value.clone();
            changed = true;
        }
        if changed && let Some(host) = self.arena[old_id].host_id {
            self.push_mutation(Mutation::SetText {
                id: host,
                text: value,
            });
            self.flag_and_bubble(old_id, FiberFlags::UPDATE);
        }
        old_id
    }

    fn update_component_fiber(&mut self, old_id: FiberId, element: ComponentElement) -> FiberId {
        let ComponentElement { render, .. } = element;
        let scope = match &self.arena[old_id].kind {
            FiberKind::Component { scope, .. } => *scope,
            _ => unreachable!("update_component_fiber on non-Component fiber"),
        };
        if let FiberKind::Component { render: stored, .. } = &mut self.arena[old_id].kind {
            *stored = render.clone();
        }
        // On a render panic keep the previous subtree (and its state) on
        // screen instead of diffing against an empty fragment.
        if let Some(rendered) = self.run_component_for(old_id, scope, &render) {
            self.reconcile_children(old_id, vec![rendered]);
        }
        old_id
    }

    fn update_fragment_fiber(&mut self, old_id: FiberId, children: Vec<Element>) -> FiberId {
        self.reconcile_children(old_id, children);
        old_id
    }

    fn update_context_fiber(&mut self, old_id: FiberId, element: ContextElement) -> FiberId {
        let ContextElement {
            type_id: _,
            type_name: _,
            value: new_value,
            children,
        } = element;

        // Swap in the new value, harvest the subscriber set so we can wake
        // them once the borrow on the arena is released.
        let subscribers: Vec<ScopeId> = match &mut self.arena[old_id].kind {
            FiberKind::Context {
                value, subscribers, ..
            } => {
                *value = new_value;
                // For now every provider update wakes every subscriber; an
                // optional `PartialEq` fast path can be added once benches
                // justify it.
                subscribers.iter().copied().collect()
            }
            _ => unreachable!("update_context_fiber on non-Context fiber"),
        };

        if !subscribers.is_empty() {
            let mut runtime = self.runtime.inner.borrow_mut();
            for scope in subscribers {
                runtime.mark_dirty(scope);
            }
        }

        self.reconcile_children(old_id, children);
        old_id
    }

    fn same_kind(old: &FiberKind, new: &Element) -> bool {
        match (old, new) {
            (FiberKind::Host { tag: stored, .. }, Element::Host(host)) => *stored == host.tag,
            (FiberKind::Text { .. }, Element::Text(_)) => true,
            // Comments materialise as text nodes at the host level — they
            // can update in place against an existing `Text` fiber.
            (FiberKind::Text { .. }, Element::Comment(_)) => true,
            (
                FiberKind::Component {
                    type_id: stored, ..
                },
                Element::Component(component),
            ) => *stored == component.type_id,
            (FiberKind::Fragment, Element::Fragment(_)) => true,
            (
                FiberKind::Context {
                    type_id: stored, ..
                },
                Element::Context(context),
            ) => *stored == context.type_id,
            _ => false,
        }
    }

    pub(crate) fn unmount(&mut self, id: FiberId) {
        let children: Vec<FiberId> = self.arena.children(id).collect();
        for child in children {
            self.unmount(child);
        }
        if let Some(host) = self.arena[id].host_id {
            self.push_mutation(Mutation::RemoveNode { id: host });
        }
        // Fire `on_unmount` callbacks before the fiber is dropped — the
        // listeners may want to look up the `host_id` one last time.
        if let FiberKind::Host {
            node_ref: Some(node_ref),
            ..
        } = &self.arena[id].kind
        {
            node_ref.clear_host_id();
        }
        match &self.arena[id].kind {
            FiberKind::Component { scope, .. } => {
                let scope = *scope;
                self.unsubscribe_scope_from_providers(scope);
                self.runtime.inner.borrow_mut().deallocate_scope(scope);
            }
            FiberKind::Context { subscribers, .. } => {
                let scopes: Vec<ScopeId> = subscribers.iter().copied().collect();
                let mut runtime = self.runtime.inner.borrow_mut();
                for scope in scopes {
                    if let Some(state) = runtime.scopes.get_mut(scope) {
                        state.subscribed_providers.remove(&id);
                    }
                }
            }
            _ => (),
        }
        self.arena.remove(id);
    }
}
