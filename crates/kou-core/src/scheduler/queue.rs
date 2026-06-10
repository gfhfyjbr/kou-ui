//! Concurrent task queue: a min-heap keyed by `(priority, enqueue_order)`.
//!
//! Used only for [`Lane::CONCURRENT`](super::lanes::Lane::CONCURRENT) work
//! (transition + idle). Blocking lanes are flushed directly from the
//! runtime's per-scope `pending_lanes` map.

use std::collections::BinaryHeap;

use rustc_hash::FxHashSet;

use super::lanes::Lane;
use crate::scope::ScopeId;

/// One scheduled concurrent re-render.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ScheduledTask {
    pub scope: ScopeId,
    pub lane: Lane,
    /// Insertion order — used as a tiebreaker so two tasks with the same
    /// priority are processed FIFO.
    pub seq: u64,
}

impl Ord for ScheduledTask {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // `BinaryHeap` is a max-heap. We want lowest priority number (= most
        // important) to pop first, then lowest `seq` (= oldest) on tie.
        // Reverse both so the natural max-heap behaves as a min-heap.
        other
            .lane
            .priority()
            .cmp(&self.lane.priority())
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

impl PartialOrd for ScheduledTask {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// FIFO-with-priority queue plus a `FxHashSet` to coalesce duplicate
/// schedules of the same scope.
#[derive(Debug, Default)]
pub struct TaskQueue {
    heap: BinaryHeap<ScheduledTask>,
    enqueued: FxHashSet<ScopeId>,
    next_seq: u64,
}

impl TaskQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Schedule `scope` at `lane`. Returns `true` if it was newly added,
    /// `false` if it was already pending. A duplicate push with a *more
    /// urgent* lane upgrades the existing entry's priority in place (keeping
    /// its original `seq` so FIFO order within a priority stays stable) —
    /// otherwise a scope first scheduled at `IDLE` would keep being deferred
    /// behind every transition even after receiving `TRANSITION` work.
    pub fn push(&mut self, scope: ScopeId, lane: Lane) -> bool {
        if !self.enqueued.insert(scope) {
            if let Some(existing) = self.heap.iter().find(|t| t.scope == scope).copied()
                && lane.priority() < existing.lane.priority()
            {
                self.heap.retain(|t| t.scope != scope);
                self.heap.push(ScheduledTask {
                    scope,
                    lane: existing.lane | lane,
                    seq: existing.seq,
                });
            }
            return false;
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.heap.push(ScheduledTask { scope, lane, seq });
        true
    }

    /// Pop the highest-priority task, or `None` if the queue is empty.
    pub fn pop(&mut self) -> Option<ScheduledTask> {
        let task = self.heap.pop()?;
        self.enqueued.remove(&task.scope);
        Some(task)
    }

    /// Peek the highest-priority task without removing it.
    pub fn peek(&self) -> Option<&ScheduledTask> {
        self.heap.peek()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn contains(&self, scope: ScopeId) -> bool {
        self.enqueued.contains(&scope)
    }

    /// Drop every task touching `scope` (e.g. when the scope unmounts).
    pub fn drop_scope(&mut self, scope: ScopeId) {
        if !self.enqueued.remove(&scope) {
            return;
        }
        self.heap.retain(|task| task.scope != scope);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slotmap::SlotMap;

    fn make_scope(map: &mut SlotMap<ScopeId, ()>) -> ScopeId {
        map.insert(())
    }

    #[test]
    fn priority_then_fifo() {
        let mut map: SlotMap<ScopeId, ()> = SlotMap::with_key();
        let a = make_scope(&mut map);
        let b = make_scope(&mut map);
        let c = make_scope(&mut map);

        let mut q = TaskQueue::new();
        q.push(a, Lane::TRANSITION);
        q.push(b, Lane::IDLE);
        q.push(c, Lane::TRANSITION);

        // TRANSITION before IDLE; A before C (FIFO inside same lane).
        assert_eq!(q.pop().unwrap().scope, a);
        assert_eq!(q.pop().unwrap().scope, c);
        assert_eq!(q.pop().unwrap().scope, b);
        assert!(q.pop().is_none());
    }

    #[test]
    fn coalesces_duplicates() {
        let mut map: SlotMap<ScopeId, ()> = SlotMap::with_key();
        let a = make_scope(&mut map);
        let mut q = TaskQueue::new();
        assert!(q.push(a, Lane::TRANSITION));
        assert!(!q.push(a, Lane::TRANSITION));
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn duplicate_push_upgrades_priority() {
        let mut map: SlotMap<ScopeId, ()> = SlotMap::with_key();
        let a = make_scope(&mut map);
        let b = make_scope(&mut map);
        let mut q = TaskQueue::new();
        q.push(a, Lane::IDLE);
        q.push(b, Lane::TRANSITION);
        // `a` receives transition work after being scheduled at IDLE — it
        // must now compete at TRANSITION priority instead of being deferred
        // behind every transition.
        assert!(!q.push(a, Lane::TRANSITION));
        assert_eq!(q.len(), 2);
        assert_eq!(q.pop().unwrap().scope, a, "upgraded entry keeps FIFO seq");
        assert_eq!(q.pop().unwrap().scope, b);
    }

    #[test]
    fn drop_scope_removes_entry() {
        let mut map: SlotMap<ScopeId, ()> = SlotMap::with_key();
        let a = make_scope(&mut map);
        let b = make_scope(&mut map);
        let mut q = TaskQueue::new();
        q.push(a, Lane::TRANSITION);
        q.push(b, Lane::IDLE);
        q.drop_scope(a);
        assert_eq!(q.len(), 1);
        assert_eq!(q.pop().unwrap().scope, b);
    }
}
