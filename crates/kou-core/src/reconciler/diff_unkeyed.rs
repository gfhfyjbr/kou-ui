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
use super::mount::Attach;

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
    // When `parent` is a fragment/component/context, `parent_host`'s child
    // list may continue past this list (e.g. a footer after the fragment) —
    // grown children must be inserted before that tail, not appended after
    // it. A host parent owns its whole child list, so `Append` is correct.
    let trailing_attach = if reconciler.arena[parent].host_id.is_some() {
        Attach::Append
    } else {
        match reconciler.host_sibling_after(parent) {
            Some(anchor) => Attach::Before(anchor),
            None => Attach::Append,
        }
    };
    for new_element in new_iter {
        let new_id =
            reconciler.create_subtree(new_element, Some(parent), parent_host, trailing_attach);
        new_fibers.push(new_id);
    }
    for &extra in &old_children[common..] {
        reconciler.unmount(extra);
    }

    reconciler.link_children(parent, &new_fibers);
}
