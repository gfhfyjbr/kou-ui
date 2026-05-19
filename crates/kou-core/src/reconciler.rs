//! Synchronous reconciler — the Phase-1 MVP.
//!
//! No double-buffering, no lanes: the reconciler mutates a single fiber tree
//! in-place. On `mount`, the whole tree is created; on each `tick`, queued
//! events are dispatched, state updates are applied, dirty scopes are
//! re-rendered, and the diff is emitted as a fresh batch of [`Mutation`]s.
//!
//! Keyed diff and double-buffering land in Phase 2.

use std::collections::VecDeque;

use kou_events::{DomEvent, EventKind};
use kou_renderer::{AttrName, AttrValue, HostId, Mutation, ROOT_ID, Renderer};
use kou_style::Style;

use crate::element::{ComponentElement, Element, EventHandler, HostElement};
use crate::fiber::{Fiber, FiberArena, FiberFlags, FiberId, FiberKind};
use crate::runtime::{ActiveRender, RuntimeHandle, with_active_render};
use crate::scope::{ScopeId, ScopeState};

/// Bridges a fiber arena with a concrete [`Renderer`].
pub struct Reconciler<R: Renderer> {
    pub renderer: R,
    pub runtime: RuntimeHandle,
    pub arena: FiberArena,
    pub root: Option<FiberId>,
    next_host_id: HostId,
    pending: Vec<Mutation>,
}

impl<R: Renderer> std::fmt::Debug for Reconciler<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reconciler")
            .field("arena_len", &self.arena.len())
            .field("root", &self.root)
            .field("next_host_id", &self.next_host_id)
            .finish()
    }
}

impl<R: Renderer> Reconciler<R> {
    pub fn new(mut renderer: R) -> Self {
        renderer.set_root(ROOT_ID);
        Self {
            renderer,
            runtime: RuntimeHandle::new(),
            arena: FiberArena::new(),
            root: None,
            next_host_id: ROOT_ID + 1,
            pending: Vec::new(),
        }
    }

    pub fn renderer(&self) -> &R {
        &self.renderer
    }

    pub fn renderer_mut(&mut self) -> &mut R {
        &mut self.renderer
    }

    pub fn runtime(&self) -> &RuntimeHandle {
        &self.runtime
    }

    fn fresh_host_id(&mut self) -> HostId {
        let id = self.next_host_id;
        self.next_host_id += 1;
        id
    }

    fn flush(&mut self) {
        if !self.pending.is_empty() {
            let muts = std::mem::take(&mut self.pending);
            self.renderer.apply_mutations(&muts);
        }
    }

    /// Mount an initial tree under the root.
    pub fn mount(&mut self, root: Element) {
        debug_assert!(self.root.is_none(), "mount called twice");
        let root_id = self.create_and_commit(root, None, ROOT_ID);
        self.root = Some(root_id);
        self.flush();
    }

    /// Process queued events + pending updates and re-render dirty scopes.
    /// Returns `true` if any work was done.
    pub fn tick(&mut self) -> bool {
        let mut events: Vec<DomEvent<HostId>> = Vec::new();
        self.renderer.poll_events(&mut events);
        let had_events = !events.is_empty();
        for ev in events {
            self.dispatch_event(ev);
        }

        let dirty = {
            let mut rt = self.runtime.inner.borrow_mut();
            rt.drain_updates();
            rt.take_dirty()
        };

        let had_dirty = !dirty.is_empty();

        let mut visited: rustc_hash::FxHashSet<ScopeId> = rustc_hash::FxHashSet::default();
        for scope in dirty {
            if !visited.insert(scope) {
                continue;
            }
            if let Some(fiber_id) = self.find_component_fiber(scope) {
                self.rerender_component(fiber_id);
            }
        }

        self.flush();
        had_events || had_dirty
    }

    // ── element → fiber (initial mount path) ────────────────────────────────

    fn create_and_commit(
        &mut self,
        element: Element,
        parent_fiber: Option<FiberId>,
        parent_host: HostId,
    ) -> FiberId {
        match element {
            Element::Host(boxed) => {
                let HostElement {
                    tag,
                    style,
                    attrs,
                    listeners,
                    children,
                    key,
                } = *boxed;
                let host = self.fresh_host_id();
                let listener_kinds: Vec<EventKind> = listeners.iter().map(|h| h.kind).collect();

                self.pending.push(Mutation::CreateElement { id: host, tag });
                self.pending.push(Mutation::SetStyle {
                    id: host,
                    style: style.clone(),
                });
                for (n, v) in &attrs {
                    self.pending.push(Mutation::SetAttribute {
                        id: host,
                        name: n.clone(),
                        value: v.clone(),
                    });
                }
                for k in &listener_kinds {
                    self.pending
                        .push(Mutation::AttachListener { id: host, kind: *k });
                }
                self.pending.push(Mutation::AppendChild {
                    parent: parent_host,
                    child: host,
                });

                let mut fiber = Fiber::new(
                    FiberKind::Host {
                        tag,
                        style,
                        attrs,
                        listener_kinds,
                        listeners,
                    },
                    key,
                );
                fiber.host_id = Some(host);
                fiber.parent = parent_fiber;
                let id = self.arena.insert(fiber);

                let mut child_ids = Vec::with_capacity(children.len());
                for c in children {
                    child_ids.push(self.create_and_commit(c, Some(id), host));
                }
                self.link_children(id, &child_ids);
                id
            }
            Element::Text(value) => {
                let host = self.fresh_host_id();
                self.pending.push(Mutation::CreateText {
                    id: host,
                    text: value.clone(),
                });
                self.pending.push(Mutation::AppendChild {
                    parent: parent_host,
                    child: host,
                });
                let mut fiber = Fiber::new(FiberKind::Text { value }, None);
                fiber.host_id = Some(host);
                fiber.parent = parent_fiber;
                self.arena.insert(fiber)
            }
            Element::Component(boxed) => {
                let ComponentElement {
                    type_id,
                    debug_name,
                    render,
                    key,
                } = *boxed;
                let scope = {
                    let mut rt = self.runtime.inner.borrow_mut();
                    rt.scopes.insert(ScopeState::new())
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

                let elem = self.run_component_for(scope, &render);
                let child_id = self.create_and_commit(elem, Some(id), parent_host);
                self.link_children(id, &[child_id]);
                id
            }
            Element::Fragment(children) => {
                let mut fiber = Fiber::new(FiberKind::Fragment, None);
                fiber.parent = parent_fiber;
                let id = self.arena.insert(fiber);
                let mut child_ids = Vec::with_capacity(children.len());
                for c in children {
                    child_ids.push(self.create_and_commit(c, Some(id), parent_host));
                }
                self.link_children(id, &child_ids);
                id
            }
        }
    }

    fn run_component_for(
        &mut self,
        scope: ScopeId,
        render_fn: &std::rc::Rc<dyn Fn() -> Element>,
    ) -> Element {
        {
            let mut rt = self.runtime.inner.borrow_mut();
            rt.scopes
                .get_mut(scope)
                .expect("scope present")
                .hooks
                .begin_render();
        }
        let ctx = ActiveRender {
            scope,
            runtime: self.runtime.clone(),
        };
        let f = render_fn.clone();
        with_active_render(ctx, move || f())
    }

    fn link_children(&mut self, parent: FiberId, children: &[FiberId]) {
        self.arena[parent].first_child = children.first().copied();
        for w in children.windows(2) {
            self.arena[w[0]].next_sibling = Some(w[1]);
        }
        if let Some(&last) = children.last() {
            self.arena[last].next_sibling = None;
        }
        for &c in children {
            self.arena[c].parent = Some(parent);
        }
    }

    fn find_component_fiber(&self, scope: ScopeId) -> Option<FiberId> {
        let mut q: VecDeque<FiberId> = VecDeque::new();
        if let Some(root) = self.root {
            q.push_back(root);
        }
        while let Some(id) = q.pop_front() {
            if let FiberKind::Component { scope: s, .. } = &self.arena[id].kind
                && *s == scope
            {
                return Some(id);
            }
            for c in self.arena.children(id) {
                q.push_back(c);
            }
        }
        None
    }

    fn nearest_host_above(&self, mut id: FiberId) -> HostId {
        // Returns the host id of the first ancestor with a host node, or ROOT.
        while let Some(p) = self.arena[id].parent {
            if let Some(host) = self.arena[p].host_id {
                return host;
            }
            id = p;
        }
        ROOT_ID
    }

    // ── update path ────────────────────────────────────────────────────────

    fn rerender_component(&mut self, fiber_id: FiberId) {
        let (scope, render_fn) = match &self.arena[fiber_id].kind {
            FiberKind::Component { scope, render, .. } => (*scope, render.clone()),
            _ => return,
        };
        let element = self.run_component_for(scope, &render_fn);
        self.reconcile_children(fiber_id, vec![element]);
    }

    fn reconcile_children(&mut self, parent: FiberId, new_children: Vec<Element>) {
        let old_children: Vec<FiberId> = self.arena.children(parent).collect();
        let parent_host = self.arena[parent]
            .host_id
            .unwrap_or_else(|| self.nearest_host_above(parent));

        let mut new_fibers: Vec<FiberId> = Vec::with_capacity(new_children.len());
        let common = old_children.len().min(new_children.len());
        let mut new_iter = new_children.into_iter();

        for &old_id in old_children.iter().take(common) {
            let new_el = new_iter.next().unwrap();
            let updated = self.update_or_replace(old_id, new_el, Some(parent), parent_host);
            new_fibers.push(updated);
        }
        for new_el in new_iter {
            let new_id = self.create_and_commit(new_el, Some(parent), parent_host);
            new_fibers.push(new_id);
        }
        for &extra in &old_children[common..] {
            self.unmount(extra);
        }

        self.link_children(parent, &new_fibers);
    }

    fn update_or_replace(
        &mut self,
        old_id: FiberId,
        new_el: Element,
        parent: Option<FiberId>,
        parent_host: HostId,
    ) -> FiberId {
        if !Self::same_kind(&self.arena[old_id].kind, &new_el) {
            self.unmount(old_id);
            return self.create_and_commit(new_el, parent, parent_host);
        }

        match new_el {
            Element::Host(boxed) => {
                let HostElement {
                    tag: _,
                    style,
                    attrs,
                    listeners,
                    children,
                    key,
                } = *boxed;
                let listener_kinds: Vec<EventKind> = listeners.iter().map(|h| h.kind).collect();
                self.update_host(old_id, style, attrs, listeners, listener_kinds, key);
                self.reconcile_children(old_id, children);
                old_id
            }
            Element::Text(value) => {
                let mut changed = false;
                if let FiberKind::Text { value: old } = &mut self.arena[old_id].kind
                    && *old != value
                {
                    *old = value.clone();
                    changed = true;
                }
                if changed && let Some(host) = self.arena[old_id].host_id {
                    self.pending.push(Mutation::SetText {
                        id: host,
                        text: value,
                    });
                    self.arena[old_id].flags |= FiberFlags::UPDATE;
                }
                old_id
            }
            Element::Component(boxed) => {
                let ComponentElement { render, .. } = *boxed;
                let scope = match &self.arena[old_id].kind {
                    FiberKind::Component { scope, .. } => *scope,
                    _ => unreachable!(),
                };
                if let FiberKind::Component { render: stored, .. } = &mut self.arena[old_id].kind {
                    *stored = render.clone();
                }
                let element = self.run_component_for(scope, &render);
                self.reconcile_children(old_id, vec![element]);
                old_id
            }
            Element::Fragment(children) => {
                self.reconcile_children(old_id, children);
                old_id
            }
        }
    }

    fn same_kind(old: &FiberKind, new: &Element) -> bool {
        match (old, new) {
            (FiberKind::Host { tag: a, .. }, Element::Host(h)) => *a == h.tag,
            (FiberKind::Text { .. }, Element::Text(_)) => true,
            (FiberKind::Component { type_id: a, .. }, Element::Component(c)) => *a == c.type_id,
            (FiberKind::Fragment, Element::Fragment(_)) => true,
            _ => false,
        }
    }

    fn update_host(
        &mut self,
        id: FiberId,
        new_style: Style,
        new_attrs: Vec<(AttrName, AttrValue)>,
        new_listeners: Vec<EventHandler>,
        new_kinds: Vec<EventKind>,
        new_key: Option<String>,
    ) {
        let host = self.arena[id].host_id;

        // style
        let mut style_changed = false;
        if let FiberKind::Host { style, .. } = &mut self.arena[id].kind
            && *style != new_style
        {
            *style = new_style.clone();
            style_changed = true;
        }
        if style_changed && let Some(h) = host {
            self.pending.push(Mutation::SetStyle {
                id: h,
                style: new_style,
            });
        }

        // attrs (Phase 1 strategy: replace wholesale on inequality)
        let mut attrs_changed = false;
        if let FiberKind::Host { attrs, .. } = &mut self.arena[id].kind
            && *attrs != new_attrs
        {
            attrs_changed = true;
        }
        if attrs_changed {
            if let FiberKind::Host {
                attrs: old_attrs, ..
            } = &self.arena[id].kind
                && let Some(h) = host
            {
                for (n, _) in old_attrs {
                    self.pending.push(Mutation::RemoveAttribute {
                        id: h,
                        name: n.clone(),
                    });
                }
                for (n, v) in &new_attrs {
                    self.pending.push(Mutation::SetAttribute {
                        id: h,
                        name: n.clone(),
                        value: v.clone(),
                    });
                }
            }
            if let FiberKind::Host { attrs, .. } = &mut self.arena[id].kind {
                *attrs = new_attrs;
            }
        }

        // listeners
        let mut detach: Vec<EventKind> = Vec::new();
        let mut attach: Vec<EventKind> = Vec::new();
        if let FiberKind::Host {
            listener_kinds,
            listeners,
            ..
        } = &mut self.arena[id].kind
        {
            for k in listener_kinds.iter() {
                if !new_kinds.contains(k) {
                    detach.push(*k);
                }
            }
            for k in &new_kinds {
                if !listener_kinds.contains(k) {
                    attach.push(*k);
                }
            }
            *listener_kinds = new_kinds;
            *listeners = new_listeners;
        }
        if let Some(h) = host {
            for k in detach {
                self.pending
                    .push(Mutation::DetachListener { id: h, kind: k });
            }
            for k in attach {
                self.pending
                    .push(Mutation::AttachListener { id: h, kind: k });
            }
        }

        self.arena[id].key = new_key;
    }

    fn unmount(&mut self, id: FiberId) {
        let kids: Vec<FiberId> = self.arena.children(id).collect();
        for k in kids {
            self.unmount(k);
        }
        if let Some(host) = self.arena[id].host_id {
            self.pending.push(Mutation::RemoveNode { id: host });
        }
        if let FiberKind::Component { scope, .. } = &self.arena[id].kind {
            let scope = *scope;
            self.runtime.inner.borrow_mut().deallocate_scope(scope);
        }
        self.arena.remove(id);
    }

    // ── event dispatch ─────────────────────────────────────────────────────

    fn dispatch_event(&mut self, event: DomEvent<HostId>) {
        let target = event.target();
        let Some(fid) = self.find_fiber_by_host(target) else {
            return;
        };
        let kind = event.kind();

        // bubble up: invoke matching listeners on this fiber and its ancestors
        let mut cur = Some(fid);
        while let Some(id) = cur {
            if let FiberKind::Host { listeners, .. } = &self.arena[id].kind {
                let callbacks: Vec<_> = listeners
                    .iter()
                    .filter(|l| l.kind == kind)
                    .map(|l| l.callback.clone())
                    .collect();
                for cb in callbacks {
                    cb(&event);
                }
            }
            cur = self.arena[id].parent;
        }
    }

    fn find_fiber_by_host(&self, host: HostId) -> Option<FiberId> {
        let mut q: VecDeque<FiberId> = VecDeque::new();
        if let Some(root) = self.root {
            q.push_back(root);
        }
        while let Some(id) = q.pop_front() {
            if self.arena[id].host_id == Some(host) {
                return Some(id);
            }
            for c in self.arena.children(id) {
                q.push_back(c);
            }
        }
        None
    }
}
