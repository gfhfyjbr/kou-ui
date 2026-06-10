//! Keyed child diff.
//!
//! Activated when every new child of a parent carries an explicit `key` and
//! every such child resolves to a host or text node (so we know its
//! `HostId`). Mixed lists fall back to [`super::diff_unkeyed`].
//!
//! Algorithm (Yew #4099 flavour, no LIS):
//! 1. Build `FxHashMap<&str, FiberId>` of old children that carry a key.
//! 2. Walk the new list once, producing the target fiber sequence:
//!    * key hit → reuse and update in place (no `AppendChild`),
//!    * key miss → mount a fresh subtree with [`Attach::Skip`].
//! 3. Unmount any old children we didn't reuse.
//! 4. Walk the target sequence right-to-left and emit `InsertBefore` /
//!    `AppendChild` to install the new ordering. The right-most child is
//!    always anchored by `None`, so it goes through `AppendChild`.
//! 5. Relink the fiber-side first-child / next-sibling list.

use kou_renderer::{HostId, Mutation, Renderer};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::element::Element;
use crate::fiber::FiberId;

use super::Reconciler;
use super::mount::Attach;

/// Caller-side gate: are we allowed to take the keyed path for this list of
/// new children? We require every element to carry a `key` *and* resolve to
/// a single host node we can address — i.e. `Host` or `Text`. Mixed or
/// component-rooted children fall back to the unkeyed strategy.
pub(super) fn can_use_keyed(children: &[Element]) -> bool {
    if children.is_empty() {
        return false;
    }
    children.iter().all(addressable_key_present)
}

fn addressable_key_present(element: &Element) -> bool {
    match element {
        Element::Host(host) => host.key.is_some(),
        _ => false,
    }
}

fn element_key(element: &Element) -> Option<&str> {
    match element {
        Element::Host(host) => host.key.as_deref(),
        _ => None,
    }
}

pub(super) fn reconcile_keyed<R>(
    reconciler: &mut Reconciler<R>,
    parent: FiberId,
    new_children: Vec<Element>,
) where
    R: Renderer,
{
    let parent_host = reconciler.arena[parent]
        .host_id
        .unwrap_or_else(|| reconciler.nearest_host_above(parent));

    let old_children: Vec<FiberId> = reconciler.arena.children(parent).collect();

    let mut old_by_key: FxHashMap<String, FiberId> = FxHashMap::default();
    for &old_id in &old_children {
        if let Some(key) = reconciler.arena[old_id].key.clone() {
            old_by_key.insert(key, old_id);
        }
    }

    // Walk new list once, produce target fiber sequence and remember which
    // entries came from a reuse (so we know the host node already exists in
    // the parent and needs a *move* rather than an *initial attach*).
    let mut targets: Vec<FiberId> = Vec::with_capacity(new_children.len());
    let mut reused: FxHashSet<FiberId> = FxHashSet::default();

    for new_element in new_children {
        let key = element_key(&new_element)
            .expect("can_use_keyed guarantees every element has a key")
            .to_owned();

        if let Some(old_id) = old_by_key.remove(&key) {
            reused.insert(old_id);
            let updated =
                reconciler.update_or_replace(old_id, new_element, Some(parent), parent_host);
            targets.push(updated);
        } else {
            let new_id =
                reconciler.create_subtree(new_element, Some(parent), parent_host, Attach::Skip);
            targets.push(new_id);
        }
    }

    // Unmount everything from the old list we did not reuse — including
    // non-keyed leftovers, since they're not addressable in the new map.
    for old_id in old_children {
        if !reused.contains(&old_id) {
            reconciler.unmount(old_id);
        }
    }

    // Place / move target fibers using right-to-left anchor walk.
    //
    // The walk's starting anchor matters when `parent` is a fragment (or
    // other non-host fiber): the host parent's child list may continue past
    // this keyed list, and seeding with `None` would `AppendChild` the
    // right-most item — dragging the whole list behind those trailing
    // siblings on every diff. Seed with the first host node *after* the
    // fragment instead.
    let mut anchor: Option<HostId> = if reconciler.arena[parent].host_id.is_some() {
        None
    } else {
        reconciler.host_sibling_after(parent)
    };
    for &fiber_id in targets.iter().rev() {
        let Some(host) = reconciler.arena[fiber_id].host_id else {
            continue;
        };
        match anchor {
            Some(anchor_host) => {
                reconciler.push_mutation(Mutation::InsertBefore {
                    parent: parent_host,
                    new_child: host,
                    anchor: anchor_host,
                });
            }
            None => {
                reconciler.push_mutation(Mutation::AppendChild {
                    parent: parent_host,
                    child: host,
                });
            }
        }
        anchor = Some(host);
    }

    reconciler.link_children(parent, &targets);
}
