//! Pluggable host adapter — lets the scheduler ask the platform "wake me up
//! again later" without `kou-core` depending on tokio / web-sys / winit.
//!
//! The default [`SyncRuntime`] simply invokes the callback right away; it is
//! enough for unit tests and platforms whose main loop already pumps the
//! scheduler on every iteration (TUI today).

use std::fmt;
use std::sync::OnceLock;
use std::time::Instant;

/// Callback the scheduler hands the host to be invoked on the next event-loop
/// turn.
pub type SchedulerCallback = Box<dyn FnOnce() + 'static>;

/// Adapter between the scheduler and the host's event loop / async runtime.
///
/// The TUI / web / native renderers each install their own implementation
/// via [`RuntimeHandle::set_host_runtime`](crate::RuntimeHandle::set_host_runtime).
pub trait SchedulerRuntime: 'static {
    /// Schedule `callback` to run on the next tick of the host event loop.
    ///
    /// Web: `queueMicrotask` / `setTimeout(0)`.
    /// TUI: push onto a queue drained by `launch_with_options`'s loop.
    /// Native: `tokio::spawn` or similar.
    fn request_callback(&self, callback: SchedulerCallback);

    /// Monotonic timestamp in milliseconds, intended for cheap comparisons
    /// (e.g. `now_ms()` to time-slice the work loop). Default uses a
    /// process-wide `Instant` baseline.
    fn now_ms(&self) -> f64 {
        instant_ms()
    }
}

/// Default no-async runtime: invokes the callback immediately.
///
/// Good enough for tests and platforms whose main loop polls the scheduler
/// on every iteration (no need for an external wakeup).
#[derive(Debug, Default)]
pub struct SyncRuntime;

impl SchedulerRuntime for SyncRuntime {
    fn request_callback(&self, callback: SchedulerCallback) {
        callback();
    }
}

/// `Box<dyn SchedulerRuntime>` debug helper.
pub(crate) struct DynRuntime(pub Box<dyn SchedulerRuntime>);

impl fmt::Debug for DynRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DynRuntime").finish_non_exhaustive()
    }
}

fn instant_ms() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    start.elapsed().as_secs_f64() * 1000.0
}
