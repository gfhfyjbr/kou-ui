//! Imperative handle to a mounted host node.
//!
//! `NodeRef` is the framework's analogue of React's `useRef(null)` for DOM
//! nodes: a user-creatable cell that the reconciler fills in with the
//! [`HostId`] of the underlying host node when the owning `HostElement`
//! mounts, and clears when it unmounts. Subscribers registered via
//! [`NodeRef::on_mount`] / [`NodeRef::on_unmount`] fire once at the
//! corresponding lifecycle moment.
//!
//! The handle is cheap to clone — internal state lives behind `Rc<RefCell<…>>`
//! so multiple closures can hold the same ref without contention.

use std::cell::RefCell;
use std::rc::Rc;

use kou_renderer::HostId;

/// Imperative handle to a mounted host node.
///
/// Hand it to a host element via [`ElementBuilder::node_ref`](crate::ElementBuilder::node_ref);
/// read [`NodeRef::current`] after mount; register lifecycle callbacks with
/// [`NodeRef::on_mount`] / [`NodeRef::on_unmount`].
#[derive(Clone, Debug)]
pub struct NodeRef {
    pub(crate) state: Rc<RefCell<NodeRefState>>,
}

pub(crate) struct NodeRefState {
    pub host_id: Option<HostId>,
    pub on_mount: Vec<Box<dyn FnOnce(HostId)>>,
    pub on_unmount: Vec<Box<dyn FnOnce()>>,
}

impl std::fmt::Debug for NodeRefState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NodeRefState")
            .field("host_id", &self.host_id)
            .finish()
    }
}

impl NodeRef {
    pub fn new() -> Self {
        Self {
            state: Rc::new(RefCell::new(NodeRefState {
                host_id: None,
                on_mount: Vec::new(),
                on_unmount: Vec::new(),
            })),
        }
    }

    /// The host id of the node this ref currently points to, or `None`
    /// before mount / after unmount.
    pub fn current(&self) -> Option<HostId> {
        self.state.borrow().host_id
    }

    /// Register a callback fired exactly once when the owning host
    /// element mounts. If the ref is already bound, the callback fires
    /// immediately with the current host id.
    pub fn on_mount(&self, cb: impl FnOnce(HostId) + 'static) {
        let already = self.state.borrow().host_id;
        if let Some(id) = already {
            cb(id);
            return;
        }
        self.state.borrow_mut().on_mount.push(Box::new(cb));
    }

    /// Register a callback fired exactly once when the owning host
    /// element unmounts.
    pub fn on_unmount(&self, cb: impl FnOnce() + 'static) {
        self.state.borrow_mut().on_unmount.push(Box::new(cb));
    }

    pub(crate) fn set_host_id(&self, id: HostId) {
        let mut state = self.state.borrow_mut();
        state.host_id = Some(id);
        let callbacks: Vec<_> = state.on_mount.drain(..).collect();
        drop(state);
        for cb in callbacks {
            cb(id);
        }
    }

    pub(crate) fn clear_host_id(&self) {
        let mut state = self.state.borrow_mut();
        state.host_id = None;
        let callbacks: Vec<_> = state.on_unmount.drain(..).collect();
        drop(state);
        for cb in callbacks {
            cb();
        }
    }
}

impl Default for NodeRef {
    fn default() -> Self {
        Self::new()
    }
}
