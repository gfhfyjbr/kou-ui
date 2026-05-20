//! Context plumbing for the reconciler.
//!
//! Before each component render we walk up from the component's fiber to
//! collect the set of contexts currently visible to it (closest provider
//! wins). After the render we drain the hook-side subscription queue and
//! attach the rendering scope to each provider it read from.
//!
//! Subscription bookkeeping is symmetric: each scope tracks the providers
//! it subscribed to in [`ScopeState::subscribed_providers`], and each
//! provider tracks its subscribers in [`FiberKind::Context::subscribers`].
//! On every render we rebuild both directions from scratch — that way a
//! component that *stops* reading a context cleanly loses its subscription.

use kou_renderer::Renderer;

use crate::fiber::{FiberId, FiberKind};
use crate::runtime::ContextEntry;
use crate::scope::ScopeId;

use super::Reconciler;

impl<R> Reconciler<R>
where
    R: Renderer,
{
    /// Populate [`Runtime::current_contexts`] with the contexts visible to
    /// the component fiber `start`. Closest provider wins per `TypeId`.
    pub(crate) fn prepare_contexts_for_fiber(&mut self, start: FiberId) {
        {
            let mut runtime = self.runtime.inner.borrow_mut();
            runtime.current_contexts.clear();
            runtime.pending_subscriptions.clear();
        }

        let mut current = self.arena[start].parent;
        let mut runtime = self.runtime.inner.borrow_mut();
        while let Some(id) = current {
            if let FiberKind::Context {
                type_id,
                type_name,
                value,
                ..
            } = &self.arena[id].kind
            {
                runtime
                    .current_contexts
                    .entry(*type_id)
                    .or_insert_with(|| ContextEntry {
                        provider: id,
                        type_name,
                        value: value.clone_box(),
                    });
            }
            current = self.arena[id].parent;
        }
    }

    /// Remove `scope` from every provider it was previously subscribed to,
    /// then clear `scope.subscribed_providers`.
    pub(crate) fn unsubscribe_scope_from_providers(&mut self, scope: ScopeId) {
        let providers: Vec<FiberId> = {
            let mut runtime = self.runtime.inner.borrow_mut();
            let Some(state) = runtime.scopes.get_mut(scope) else {
                return;
            };
            state.subscribed_providers.drain().collect()
        };

        for provider in providers {
            if let Some(fiber) = self.arena.get_mut(provider)
                && let FiberKind::Context { subscribers, .. } = &mut fiber.kind
            {
                subscribers.remove(&scope);
            }
        }
    }

    /// Move the pending `(provider, scope)` subscription queue into the
    /// provider fibers and the scopes' subscription sets.
    pub(crate) fn flush_pending_subscriptions(&mut self) {
        let pending: Vec<(FiberId, ScopeId)> = {
            let mut runtime = self.runtime.inner.borrow_mut();
            std::mem::take(&mut runtime.pending_subscriptions)
        };
        for (provider, scope) in pending {
            if let Some(fiber) = self.arena.get_mut(provider)
                && let FiberKind::Context { subscribers, .. } = &mut fiber.kind
            {
                subscribers.insert(scope);
            }
            let mut runtime = self.runtime.inner.borrow_mut();
            if let Some(state) = runtime.scopes.get_mut(scope) {
                state.subscribed_providers.insert(provider);
            }
        }
    }
}
