//! Host-element prop diff: style, attributes, listeners.
//!
//! Phase 1 strategy: wholesale replacement on inequality — when *any* attr
//! differs we emit a remove-then-set sequence for the union of the two
//! attr sets. Cheap, easy to audit, suboptimal in raw mutation count.
//! Phase 2 will likely add a per-attr diff once benchmarks justify it.

use kou_events::EventKind;
use kou_renderer::{AttrName, AttrValue, HostId, Mutation, Renderer};
use kou_style::Style;

use crate::element::EventHandler;
use crate::fiber::{FiberFlags, FiberId, FiberKind};

use super::Reconciler;

impl<R> Reconciler<R>
where
    R: Renderer,
{
    pub(crate) fn update_host(
        &mut self,
        id: FiberId,
        new_style: Style,
        new_attrs: Vec<(AttrName, AttrValue)>,
        new_listeners: Vec<EventHandler>,
        new_kinds: Vec<EventKind>,
        new_key: Option<String>,
    ) {
        let host = self.arena[id].host_id;
        let mutations_before = self.pending_len();

        self.diff_style(id, host, new_style);
        self.diff_attrs(id, host, new_attrs);
        self.diff_listeners(id, host, new_listeners, new_kinds);

        if self.pending_len() != mutations_before {
            self.flag_and_bubble(id, FiberFlags::UPDATE);
        }

        self.arena[id].key = new_key;
    }

    fn diff_style(&mut self, id: FiberId, host: Option<HostId>, new_style: Style) {
        let mut changed = false;
        if let FiberKind::Host { style, .. } = &mut self.arena[id].kind
            && **style != new_style
        {
            **style = new_style.clone();
            changed = true;
        }
        if changed && let Some(host_id) = host {
            self.push_mutation(Mutation::SetStyle {
                id: host_id,
                style: new_style,
            });
        }
    }

    fn diff_attrs(
        &mut self,
        id: FiberId,
        host: Option<HostId>,
        new_attrs: Vec<(AttrName, AttrValue)>,
    ) {
        let old_attr_names: Vec<AttrName> = match &self.arena[id].kind {
            FiberKind::Host { attrs, .. } if *attrs != new_attrs => {
                attrs.iter().map(|(name, _)| name.clone()).collect()
            }
            _ => return,
        };

        if let Some(host_id) = host {
            for name in old_attr_names {
                self.push_mutation(Mutation::RemoveAttribute { id: host_id, name });
            }
            for (name, value) in &new_attrs {
                self.push_mutation(Mutation::SetAttribute {
                    id: host_id,
                    name: name.clone(),
                    value: value.clone(),
                });
            }
        }
        if let FiberKind::Host { attrs, .. } = &mut self.arena[id].kind {
            *attrs = new_attrs;
        }
    }

    fn diff_listeners(
        &mut self,
        id: FiberId,
        host: Option<HostId>,
        new_listeners: Vec<EventHandler>,
        new_kinds: Vec<EventKind>,
    ) {
        let mut detach: Vec<EventKind> = Vec::new();
        let mut attach: Vec<EventKind> = Vec::new();
        if let FiberKind::Host {
            listener_kinds,
            listeners,
            ..
        } = &mut self.arena[id].kind
        {
            for kind in listener_kinds.iter() {
                if !new_kinds.contains(kind) {
                    detach.push(*kind);
                }
            }
            for kind in &new_kinds {
                if !listener_kinds.contains(kind) {
                    attach.push(*kind);
                }
            }
            *listener_kinds = new_kinds;
            *listeners = new_listeners;
        }
        if let Some(host_id) = host {
            for kind in detach {
                self.push_mutation(Mutation::DetachListener { id: host_id, kind });
            }
            for kind in attach {
                self.push_mutation(Mutation::AttachListener { id: host_id, kind });
            }
        }
    }
}
