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

    /// Schedule `callback` to run as soon as the host loop turns over
    /// **at or after** `at`.
    ///
    /// Hosts with a real timer queue (TUI's `TuiHostRuntime`, web's
    /// `setTimeout`) override this so a sleeping event loop wakes exactly
    /// when the deadline passes instead of polling every frame. The
    /// default implementation falls back to [`request_callback`]
    /// (next-turn, ignoring the deadline) — timer hooks built on top of
    /// this treat such hosts as "no timing facility" and fire early
    /// rather than spin.
    ///
    /// [`request_callback`]: Self::request_callback
    fn request_callback_at(&self, at: Instant, callback: SchedulerCallback) {
        let _ = at;
        self.request_callback(callback);
    }

    /// Whether [`request_callback`](Self::request_callback) defers the
    /// callback to a later loop turn (`true`) or invokes it inline
    /// (`false`, like [`SyncRuntime`]).
    ///
    /// Timer hooks check this before arming self-re-scheduling callback
    /// chains: re-arming on an inline runtime would recurse forever, so
    /// they degrade to no-ops instead.
    fn defers_callbacks(&self) -> bool {
        true
    }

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

    fn defers_callbacks(&self) -> bool {
        false
    }
}

/// `Rc<dyn SchedulerRuntime>` debug helper.
///
/// Stored as an `Rc` (not a `Box`) so callers can clone the adapter out of
/// the runtime's `RefCell` borrow *before* invoking it — inline runtimes
/// like [`SyncRuntime`] run the callback immediately, and that callback may
/// legitimately need to borrow the runtime mutably (e.g. a setter).
pub(crate) struct DynRuntime(pub std::rc::Rc<dyn SchedulerRuntime>);

impl Clone for DynRuntime {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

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
