//! Host adapter that lets hooks ask the TUI event loop to wake them up on
//! the next iteration — the building block behind `use_animation_frame_when`
//! and the timer hooks (`use_timeout` / `use_interval`).
//!
//! The loop in [`launch_with_options`](crate::launch_with_options) installs
//! a [`TuiHostRuntime`] on the reconciler before entering the run loop, then
//! drains every queued callback once per turn (after the synchronous
//! `tick` + concurrent slice, before paint). Hooks call
//! [`kou_core::RuntimeHandle::request_host_callback`] to enqueue work; the
//! callbacks usually flip a `use_state` setter, which marks the owning
//! scope dirty and forces a re-render on the next iteration.
//!
//! Deadline callbacks (`request_callback_at`) land in a separate min-heap.
//! They are only released by [`drain`](TuiHostRuntime::drain) once their
//! deadline has passed, and [`next_deadline`](TuiHostRuntime::next_deadline)
//! lets the loop shorten its poll just enough to wake exactly when the
//! earliest timer is due — a pending 1 s timer therefore costs one wake-up,
//! not sixty.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::rc::Rc;
use std::time::Instant;

use kou_core::{SchedulerCallback, SchedulerRuntime};

/// One deadline callback parked in the timer heap. Ordered by `at`
/// (earliest first), with `seq` as a FIFO tie-breaker so two timers due at
/// the same instant fire in registration order.
struct TimerEntry {
    at: Instant,
    seq: u64,
    callback: SchedulerCallback,
}

impl PartialEq for TimerEntry {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at && self.seq == other.seq
    }
}

impl Eq for TimerEntry {}

impl PartialOrd for TimerEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TimerEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // `BinaryHeap` is a max-heap; invert so the earliest deadline
        // (smallest `at`, then smallest `seq`) sits on top.
        (other.at, other.seq).cmp(&(self.at, self.seq))
    }
}

/// Single-threaded queue of host wake-up callbacks plus a timer heap for
/// deadline callbacks. Cheap to clone — every clone shares the same inner
/// state.
#[derive(Clone, Default)]
pub struct TuiHostRuntime {
    pending: Rc<RefCell<Vec<SchedulerCallback>>>,
    timers: Rc<RefCell<BinaryHeap<TimerEntry>>>,
    timer_seq: Rc<RefCell<u64>>,
}

impl std::fmt::Debug for TuiHostRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TuiHostRuntime")
            .field("pending", &self.pending.borrow().len())
            .field("timers", &self.timers.borrow().len())
            .finish_non_exhaustive()
    }
}

impl TuiHostRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    /// Move every queued next-turn callback — plus every timer whose
    /// deadline has passed — out of the runtime so the caller can run
    /// them. Re-entrant: a callback that pushes new work via
    /// [`SchedulerRuntime::request_callback`] simply queues for the next
    /// drain.
    pub fn drain(&self) -> Vec<SchedulerCallback> {
        let mut callbacks = std::mem::take(&mut *self.pending.borrow_mut());
        let now = Instant::now();
        let mut timers = self.timers.borrow_mut();
        while timers.peek().is_some_and(|entry| entry.at <= now) {
            let entry = timers.pop().expect("peeked entry must pop");
            callbacks.push(entry.callback);
        }
        callbacks
    }

    /// `true` if any *next-turn* wake-ups are still pending. Parked timers
    /// don't count — they wake the loop through
    /// [`next_deadline`](Self::next_deadline) instead, so an idle app with
    /// one slow interval doesn't get frame-paced at 60 Hz.
    pub fn has_pending(&self) -> bool {
        !self.pending.borrow().is_empty()
    }

    /// Earliest parked timer deadline, if any. The host loop clamps its
    /// next poll to this instant so the timer fires on time even when no
    /// events arrive.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.timers.borrow().peek().map(|entry| entry.at)
    }
}

impl SchedulerRuntime for TuiHostRuntime {
    fn request_callback(&self, callback: SchedulerCallback) {
        self.pending.borrow_mut().push(callback);
    }

    fn request_callback_at(&self, at: Instant, callback: SchedulerCallback) {
        let mut seq = self.timer_seq.borrow_mut();
        *seq += 1;
        self.timers.borrow_mut().push(TimerEntry {
            at,
            seq: *seq,
            callback,
        });
    }
}
