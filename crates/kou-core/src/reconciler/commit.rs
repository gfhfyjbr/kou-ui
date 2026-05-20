//! Commit walker — populated in step 6 of Phase 2.
//!
//! Splits the current eager mutation pipeline into a render phase (build the
//! fiber tree, mark `FiberFlags`) and a commit phase that walks the tree
//! once, skipping subtrees without `SUBTREE_DIRTY`. The implementation lands
//! once keyed diff is in place.
