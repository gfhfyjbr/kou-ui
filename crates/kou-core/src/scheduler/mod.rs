//! Scheduler primitives: lanes, a concurrent priority queue, a per-thread
//! "current lane" stack, and a pluggable host adapter for waking the loop.
//!
//! The actual work loop lives in [`crate::reconciler`] — `Reconciler::tick`
//! drains blocking lanes synchronously, `Reconciler::tick_concurrent`
//! time-slices concurrent ones until a deadline is reached.

pub mod lanes;
pub mod queue;
pub mod runtime;
pub mod transition;

use std::time::{Duration, Instant};

pub use lanes::Lane;
pub use queue::{ScheduledTask, TaskQueue};
pub(crate) use runtime::DynRuntime;
pub use runtime::{SchedulerCallback, SchedulerRuntime, SyncRuntime};
pub use transition::{TransitionGuard, current_lane, with_lane};

/// Time-slicing budget the reconciler tracks while draining
/// [`Lane::CONCURRENT`](Lane::CONCURRENT) work.
#[derive(Copy, Clone, Debug)]
pub struct WorkBudget {
    pub deadline: Instant,
}

impl WorkBudget {
    /// Budget that allows at most `budget` of wall-clock work before yielding.
    pub fn for_duration(budget: Duration) -> Self {
        Self {
            deadline: Instant::now() + budget,
        }
    }

    /// Budget that never yields — useful for tests and for forcing a sync
    /// flush of all concurrent work.
    pub fn unlimited() -> Self {
        Self {
            deadline: Instant::now() + Duration::from_secs(60 * 60),
        }
    }

    /// `true` once the deadline has been reached.
    pub fn should_yield(self) -> bool {
        Instant::now() >= self.deadline
    }
}
