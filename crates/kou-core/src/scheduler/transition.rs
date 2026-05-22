//! Per-thread "currently-active lane" stack used by `use_transition` and
//! signal setters to label their updates without threading a lane parameter
//! through every API.
//!
//! Default is [`Lane::DEFAULT`]. Inside a `start_transition(|| { … })` body
//! it flips to [`Lane::TRANSITION`]; nested guards stack and restore on
//! `Drop`, so accidental panics still leave the thread-local in a sane
//! state.

use std::cell::Cell;

use super::lanes::Lane;

thread_local! {
    static CURRENT_LANE: Cell<Lane> = const { Cell::new(Lane::DEFAULT) };
}

/// The lane all new updates posted on this thread are tagged with right now.
pub fn current_lane() -> Lane {
    CURRENT_LANE.with(Cell::get)
}

/// Run `f` with [`current_lane`] set to `lane`. Restores the previous lane on
/// scope exit, even on panic.
pub fn with_lane<R>(lane: Lane, f: impl FnOnce() -> R) -> R {
    let prev = CURRENT_LANE.with(|c| c.replace(lane));
    struct Guard {
        prev: Lane,
    }
    impl Drop for Guard {
        fn drop(&mut self) {
            CURRENT_LANE.with(|c| c.set(self.prev));
        }
    }
    let _g = Guard { prev };
    f()
}

/// RAII guard for the same effect as [`with_lane`] when you cannot wrap a
/// closure (e.g. an FFI boundary). Drop restores the previous lane.
#[must_use = "the guard restores the previous lane on drop"]
pub struct TransitionGuard {
    prev: Lane,
}

impl TransitionGuard {
    /// Activate `lane` as the current one until the returned guard is
    /// dropped.
    pub fn enter(lane: Lane) -> Self {
        let prev = CURRENT_LANE.with(|c| c.replace(lane));
        Self { prev }
    }
}

impl std::fmt::Debug for TransitionGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransitionGuard")
            .field("prev", &self.prev)
            .finish()
    }
}

impl Drop for TransitionGuard {
    fn drop(&mut self) {
        CURRENT_LANE.with(|c| c.set(self.prev));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_lane() {
        assert_eq!(current_lane(), Lane::DEFAULT);
    }

    #[test]
    fn with_lane_restores() {
        let inner = with_lane(Lane::TRANSITION, current_lane);
        assert_eq!(inner, Lane::TRANSITION);
        assert_eq!(current_lane(), Lane::DEFAULT);
    }

    #[test]
    fn with_lane_restores_on_panic() {
        let result = std::panic::catch_unwind(|| {
            with_lane(Lane::TRANSITION, || panic!("boom"));
        });
        assert!(result.is_err());
        assert_eq!(current_lane(), Lane::DEFAULT);
    }

    #[test]
    fn nested_guards_stack() {
        with_lane(Lane::TRANSITION, || {
            assert_eq!(current_lane(), Lane::TRANSITION);
            with_lane(Lane::IDLE, || {
                assert_eq!(current_lane(), Lane::IDLE);
            });
            assert_eq!(current_lane(), Lane::TRANSITION);
        });
        assert_eq!(current_lane(), Lane::DEFAULT);
    }
}
