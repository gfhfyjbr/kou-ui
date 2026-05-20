//! Position-based child diff — the default until every child carries a `key`.
//!
//! Walks both lists in parallel, updating fibers in place; trailing extras
//! are mounted or unmounted as needed. No moves are emitted: this strategy
//! is `O(n)` but does the wrong thing for shuffled lists with stable
//! identity — that's why Phase 2 adds [`super::diff_keyed`].

use kou_renderer::Renderer;

use crate::element::Element;
use crate::fiber::FiberId;

use super::Reconciler;

pub(super) fn reconcile_unkeyed<R>(
    reconciler: &mut Reconciler<R>,
    parent: FiberId,
    new_children: Vec<Element>,
) where
    R: Renderer,
{
    let old_children: Vec<FiberId> = reconciler.arena.children(parent).collect();
    let parent_host = reconciler.arena[parent]
        .host_id
        .unwrap_or_else(|| reconciler.nearest_host_above(parent));

    let mut new_fibers: Vec<FiberId> = Vec::with_capacity(new_children.len());
    let common = old_children.len().min(new_children.len());
    let mut new_iter = new_children.into_iter();

    for &old_id in old_children.iter().take(common) {
        let new_element = new_iter
            .next()
            .expect("common bound guarantees an element here");
        let updated = reconciler.update_or_replace(old_id, new_element, Some(parent), parent_host);
        new_fibers.push(updated);
    }
    for new_element in new_iter {
        let new_id = reconciler.create_and_commit(new_element, Some(parent), parent_host);
        new_fibers.push(new_id);
    }
    for &extra in &old_children[common..] {
        reconciler.unmount(extra);
    }

    reconciler.link_children(parent, &new_fibers);
}
