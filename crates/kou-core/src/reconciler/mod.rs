//! Synchronous reconciler — the Phase-1 MVP, on the road to Phase 2.
//!
//! No double-buffering, no lanes: the reconciler mutates a single fiber tree
//! in-place. On `mount`, the whole tree is created; on each `tick`, queued
//! events are dispatched, state updates are applied, dirty scopes are
//! re-rendered, and the diff is emitted as a fresh batch of [`Mutation`]s.
//!
//! Phase 2 splits the work across submodules:
//! * [`mount`] — initial mount path,
//! * [`update`] — re-render and update dispatch,
//! * [`diff_unkeyed`] — front-to-front child diff (current default),
//! * [`diff_keyed`] — keyed child diff (added in Phase 2),
//! * [`diff_props`] — host style/attrs/listeners diff,
//! * [`commit`] — render → commit split with effect-list (Phase 2).

mod context;
mod diff_keyed;
mod diff_props;
mod diff_unkeyed;
mod mount;
mod update;

pub mod commit;

use std::collections::VecDeque;

use kou_events::DomEvent;
use kou_renderer::{HostId, Mutation, ROOT_ID, Renderer};

use crate::fiber::{FiberArena, FiberFlags, FiberId, FiberKind};
use crate::runtime::RuntimeHandle;
use crate::scope::ScopeId;

/// Bridges a fiber arena with a concrete [`Renderer`].
pub struct Reconciler<R>
where
    R: Renderer,
{
    pub renderer: R,
    pub runtime: RuntimeHandle,
    pub arena: FiberArena,
    pub root: Option<FiberId>,
    next_host_id: HostId,
    pending: Vec<Mutation>,
}

impl<R> std::fmt::Debug for Reconciler<R>
where
    R: Renderer,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reconciler")
            .field("arena_len", &self.arena.len())
            .field("root", &self.root)
            .field("next_host_id", &self.next_host_id)
            .finish()
    }
}

impl<R> Reconciler<R>
where
    R: Renderer,
{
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

    pub(crate) fn fresh_host_id(&mut self) -> HostId {
        let id = self.next_host_id;
        self.next_host_id += 1;
        id
    }

    pub(crate) fn push_mutation(&mut self, mutation: Mutation) {
        self.pending.push(mutation);
    }

    pub(crate) fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub(crate) fn flush(&mut self) {
        if !self.pending.is_empty() {
            let mutations = std::mem::take(&mut self.pending);
            self.renderer.apply_mutations(&mutations);
        }
    }

    /// Mount an initial tree under the root.
    pub fn mount(&mut self, root: crate::element::Element) {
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
        for event in events {
            self.dispatch_event(event);
        }

        let dirty = {
            let mut runtime = self.runtime.inner.borrow_mut();
            runtime.drain_updates();
            runtime.take_dirty()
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

    pub(crate) fn link_children(&mut self, parent: FiberId, children: &[FiberId]) {
        self.arena[parent].first_child = children.first().copied();
        for window in children.windows(2) {
            self.arena[window[0]].next_sibling = Some(window[1]);
        }
        if let Some(&last) = children.last() {
            self.arena[last].next_sibling = None;
        }
        for &child in children {
            self.arena[child].parent = Some(parent);
        }
    }

    pub(crate) fn find_component_fiber(&self, scope: ScopeId) -> Option<FiberId> {
        let mut queue: VecDeque<FiberId> = VecDeque::new();
        if let Some(root) = self.root {
            queue.push_back(root);
        }
        while let Some(id) = queue.pop_front() {
            if let FiberKind::Component { scope: stored, .. } = &self.arena[id].kind
                && *stored == scope
            {
                return Some(id);
            }
            for child in self.arena.children(id) {
                queue.push_back(child);
            }
        }
        None
    }

    pub(crate) fn nearest_host_above(&self, mut id: FiberId) -> HostId {
        while let Some(parent) = self.arena[id].parent {
            if let Some(host) = self.arena[parent].host_id {
                return host;
            }
            id = parent;
        }
        ROOT_ID
    }

    /// Set `flag` on `fiber_id` and propagate `FiberFlags::SUBTREE_DIRTY`
    /// up the parent chain so a future commit walker can skip clean
    /// subtrees. Stops as soon as an ancestor is already marked.
    pub(crate) fn flag_and_bubble(&mut self, fiber_id: FiberId, flag: FiberFlags) {
        self.arena[fiber_id].flags |= flag;
        let mut current = self.arena[fiber_id].parent;
        while let Some(parent) = current {
            let already_marked = self.arena[parent]
                .flags
                .contains(FiberFlags::SUBTREE_DIRTY);
            self.arena[parent].flags |= FiberFlags::SUBTREE_DIRTY;
            if already_marked {
                break;
            }
            current = self.arena[parent].parent;
        }
    }

    fn dispatch_event(&mut self, event: DomEvent<HostId>) {
        let target = event.target();
        // `ROOT_ID` is the renderer's virtual root — no fiber lives at
        // that host id, so unconditional dispatch would drop the event.
        // Walk down from the app's root fiber to its first descendant
        // with a `host_id`: that's the outermost element of the user's
        // tree, and a global keyboard event must bubble starting there.
        let fiber_id = match self.find_fiber_by_host(target) {
            Some(id) => id,
            None if target == ROOT_ID => match self.outermost_host_fiber() {
                Some(id) => id,
                None => return,
            },
            None => return,
        };
        let kind = event.kind();

        // bubble up: invoke matching listeners on this fiber and its ancestors
        let mut current = Some(fiber_id);
        while let Some(id) = current {
            if let FiberKind::Host { listeners, .. } = &self.arena[id].kind {
                let callbacks: Vec<_> = listeners
                    .iter()
                    .filter(|listener| listener.kind == kind)
                    .map(|listener| listener.callback.clone())
                    .collect();
                for callback in callbacks {
                    callback(&event);
                }
            }
            current = self.arena[id].parent;
        }
    }

    /// Walk down from the app's root fiber until we hit the first fiber
    /// that owns a host node. That's the outermost `<div>` / `<span>` /
    /// text of the user's tree — the natural target for a "global"
    /// keyboard event with no focused element.
    fn outermost_host_fiber(&self) -> Option<FiberId> {
        let mut stack = vec![self.root?];
        while let Some(id) = stack.pop() {
            if self.arena[id].host_id.is_some() {
                return Some(id);
            }
            // Push children in reverse so the leftmost child is visited
            // first when the stack pops — natural document order.
            let children: Vec<FiberId> = self.arena.children(id).collect();
            for child in children.into_iter().rev() {
                stack.push(child);
            }
        }
        None
    }

    fn find_fiber_by_host(&self, host: HostId) -> Option<FiberId> {
        let mut queue: VecDeque<FiberId> = VecDeque::new();
        if let Some(root) = self.root {
            queue.push_back(root);
        }
        while let Some(id) = queue.pop_front() {
            if self.arena[id].host_id == Some(host) {
                return Some(id);
            }
            for child in self.arena.children(id) {
                queue.push_back(child);
            }
        }
        None
    }
}
