//! Host adapter that lets hooks ask the TUI event loop to wake them up on
//! the next iteration — the building block behind `use_animation_frame_when`.
//!
//! The loop in [`launch_with_options`](crate::launch_with_options) installs
//! a [`TuiHostRuntime`] on the reconciler before entering the run loop, then
//! drains every queued callback once per turn (after the synchronous
//! `tick` + concurrent slice, before paint). Hooks call
//! [`kou_core::RuntimeHandle::request_host_callback`] to enqueue work; the
//! callbacks usually flip a `use_state` setter, which marks the owning
//! scope dirty and forces a re-render on the next iteration.

use std::cell::RefCell;
use std::rc::Rc;

use kou_core::{SchedulerCallback, SchedulerRuntime};

/// Single-threaded queue of host wake-up callbacks. Cheap to clone — every
/// clone shares the same inner `RefCell<Vec>`.
#[derive(Clone, Default)]
pub struct TuiHostRuntime {
    pending: Rc<RefCell<Vec<SchedulerCallback>>>,
}

impl std::fmt::Debug for TuiHostRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TuiHostRuntime")
            .field("pending", &self.pending.borrow().len())
            .finish_non_exhaustive()
    }
}

impl TuiHostRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    /// Move every queued callback out of the runtime so the caller can run
    /// them. Re-entrant: a callback that pushes new work via
    /// [`SchedulerRuntime::request_callback`] simply queues for the next
    /// drain.
    pub fn drain(&self) -> Vec<SchedulerCallback> {
        std::mem::take(&mut *self.pending.borrow_mut())
    }

    /// `true` if any wake-ups are still pending.
    pub fn has_pending(&self) -> bool {
        !self.pending.borrow().is_empty()
    }
}

impl SchedulerRuntime for TuiHostRuntime {
    fn request_callback(&self, callback: SchedulerCallback) {
        self.pending.borrow_mut().push(callback);
    }
}
