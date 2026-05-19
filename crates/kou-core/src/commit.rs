//! Commit-phase utilities.
//!
//! In Phase 1 the reconciler builds mutations inline; this module stays as a
//! placeholder for Phase 2's effect-list / double-buffer commit walker.

use kou_renderer::Mutation;

/// Apply a batch of mutations to a renderer. Identity for now — exists so that
/// the public API is forward-compatible with later phases that may add
/// instrumentation or batching here.
pub fn commit(renderer: &mut dyn kou_renderer::Renderer, mutations: &[Mutation]) {
    renderer.apply_mutations(mutations);
}
