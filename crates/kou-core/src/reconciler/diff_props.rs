//! Host-element prop diff: style, attributes, listeners.
//!
//! Phase 1 strategy: wholesale replacement on inequality — when *any* attr
//! differs we emit a remove-then-set sequence for the union of the two
//! attr sets. Cheap, easy to audit, suboptimal in raw mutation count.
//! Phase 2 will likely add a per-attr diff once benchmarks justify it.
//!
//! Volatile attributes (`value` / `checked` / `selected` / `indeterminate`)
//! are re-applied every render regardless of equality — the user (or the
//! browser) may have moved the live property since the last commit. See
//! [`PropMode::PropertyVolatile`].

use kou_events::EventKind;
use kou_renderer::{AttrName, AttrValue, HostId, Mutation, PropMode, Renderer};
use kou_style::Style;

use crate::element::EventHandler;
use crate::fiber::{FiberFlags, FiberId, FiberKind};
use crate::node_ref::NodeRef;

use super::Reconciler;

impl<R> Reconciler<R>
where
    R: Renderer,
{
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_host(
        &mut self,
        id: FiberId,
        new_style: Style,
        new_attrs: Vec<(AttrName, AttrValue, PropMode)>,
        new_listeners: Vec<EventHandler>,
        new_kinds: Vec<EventKind>,
        new_key: Option<String>,
        new_node_ref: Option<NodeRef>,
        new_inner_html: Option<String>,
    ) {
        let host = self.arena[id].host_id;
        let mutations_before = self.pending_len();

        self.diff_style(id, host, new_style);
        self.diff_attrs(id, host, new_attrs);
        self.diff_inner_html(id, host, new_inner_html);
        self.diff_listeners(id, host, new_listeners, new_kinds);
        self.swap_node_ref(id, host, new_node_ref);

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
        new_attrs: Vec<(AttrName, AttrValue, PropMode)>,
    ) {
        // Bucket the new list by mode so volatile props can be re-applied
        // even when the framework's last-seen value matches.
        let has_volatile = new_attrs.iter().any(|(_, _, mode)| {
            matches!(
                mode,
                PropMode::PropertyVolatile | PropMode::AttributeVolatile
            )
        });

        let old_attrs: Vec<(AttrName, AttrValue, PropMode)> = match &self.arena[id].kind {
            FiberKind::Host { attrs, .. } => attrs.clone(),
            _ => return,
        };

        if !has_volatile && old_attrs == new_attrs {
            return;
        }

        if let Some(host_id) = host {
            for (name, _, mode) in &old_attrs {
                match *mode {
                    PropMode::Property | PropMode::PropertyVolatile => {
                        self.push_mutation(Mutation::RemoveProperty {
                            id: host_id,
                            name: *name,
                        });
                    }
                    _ => {
                        self.push_mutation(Mutation::RemoveAttribute {
                            id: host_id,
                            name: *name,
                        });
                    }
                }
            }
            for (name, value, mode) in &new_attrs {
                match *mode {
                    PropMode::Property | PropMode::PropertyVolatile => {
                        self.push_mutation(Mutation::SetProperty {
                            id: host_id,
                            name: *name,
                            value: value.clone(),
                        });
                    }
                    _ => {
                        self.push_mutation(Mutation::SetAttribute {
                            id: host_id,
                            name: *name,
                            value: value.clone(),
                        });
                    }
                }
            }
        }
        if let FiberKind::Host { attrs, .. } = &mut self.arena[id].kind {
            *attrs = new_attrs;
        }
    }

    fn diff_inner_html(
        &mut self,
        id: FiberId,
        host: Option<HostId>,
        new_inner_html: Option<String>,
    ) {
        let changed = match &self.arena[id].kind {
            FiberKind::Host { inner_html, .. } => *inner_html != new_inner_html,
            _ => false,
        };
        if !changed {
            return;
        }
        if let (Some(host_id), Some(html)) = (host, new_inner_html.as_ref()) {
            self.push_mutation(Mutation::SetInnerHtml {
                id: host_id,
                html: html.clone(),
            });
        }
        if let FiberKind::Host { inner_html, .. } = &mut self.arena[id].kind {
            *inner_html = new_inner_html;
        }
    }

    fn swap_node_ref(
        &mut self,
        id: FiberId,
        host: Option<HostId>,
        new_node_ref: Option<NodeRef>,
    ) {
        let old_node_ref = match &self.arena[id].kind {
            FiberKind::Host { node_ref, .. } => node_ref.clone(),
            _ => None,
        };
        // Swap state on the live fiber first so subsequent unmount can see
        // the new ref (defensive — same render cycle doesn't unmount).
        if let FiberKind::Host { node_ref, .. } = &mut self.arena[id].kind {
            *node_ref = new_node_ref.clone();
        }
        // Detach old ref if it pointed at this very host, then bind the
        // new one to the current host id.
        if let Some(old) = old_node_ref
            && old.current() == host
            && new_node_ref
                .as_ref()
                .is_none_or(|nr| !std::rc::Rc::ptr_eq(&nr.state, &old.state))
        {
            old.clear_host_id();
        }
        if let (Some(new), Some(host_id)) = (new_node_ref, host)
            && new.current() != Some(host_id)
        {
            new.set_host_id(host_id);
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
        let mut attach: Vec<(EventKind, kou_renderer::ListenerOptions)> = Vec::new();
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
                    let options = new_listeners
                        .iter()
                        .find(|l| l.kind == *kind)
                        .map(|l| l.options)
                        .unwrap_or_default();
                    attach.push((*kind, options));
                }
            }
            *listener_kinds = new_kinds;
            *listeners = new_listeners;
        }
        if let Some(host_id) = host {
            for kind in detach {
                self.push_mutation(Mutation::DetachListener { id: host_id, kind });
            }
            for (kind, options) in attach {
                self.push_mutation(Mutation::AttachListener {
                    id: host_id,
                    kind,
                    options,
                });
            }
        }
    }
}
