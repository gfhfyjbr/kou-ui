//! Lane priority bitmask — React's `lanes` model adapted to Rust.
//!
//! A scope can carry pending updates in any combination of lanes; the
//! scheduler processes them highest-priority-first. Sync lanes flush
//! immediately during [`Reconciler::tick`](crate::Reconciler::tick);
//! concurrent lanes (`TRANSITION`, `IDLE`) are time-sliced through
//! [`Reconciler::tick_concurrent`](crate::Reconciler::tick_concurrent).

use bitflags::bitflags;

bitflags! {
    /// Priority bitmask. Each bit is one lane; a scope's `pending_lanes` is
    /// the union of all lanes that currently want to re-render it.
    ///
    /// Order from highest to lowest priority:
    /// `SYNC` < `INPUT_CONTINUOUS` < `DEFAULT` < `RETRY` < `TRANSITION` < `IDLE`.
    #[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Hash)]
    pub struct Lane: u32 {
        /// User-facing synchronous: discrete events (click, keydown, input)
        /// and their direct consequences. Flushed before paint.
        const SYNC             = 1 << 0;
        /// Continuous synchronous: pointermove, wheel, scroll — bursty
        /// events whose latest update wins.
        const INPUT_CONTINUOUS = 1 << 1;
        /// The default priority for `setState` outside any classification.
        const DEFAULT          = 1 << 2;
        /// Retry of a suspended boundary that just resolved.
        const RETRY            = 1 << 3;
        /// `startTransition` work — deferrable, time-sliceable.
        const TRANSITION       = 1 << 4;
        /// Lowest priority: never blocks frames.
        const IDLE             = 1 << 5;
    }
}

impl Lane {
    /// Bitmask of lanes drained synchronously inside
    /// [`Reconciler::tick`](crate::Reconciler::tick).
    pub const BLOCKING: Self = Self::SYNC
        .union(Self::INPUT_CONTINUOUS)
        .union(Self::DEFAULT)
        .union(Self::RETRY);

    /// Bitmask of lanes deferred to
    /// [`Reconciler::tick_concurrent`](crate::Reconciler::tick_concurrent).
    pub const CONCURRENT: Self = Self::TRANSITION.union(Self::IDLE);

    /// Lowest-numbered lane bit set in `self`, or `Lane::empty()`.
    ///
    /// Lower bit number ⇒ higher priority.
    pub fn highest(self) -> Lane {
        for lane in [
            Lane::SYNC,
            Lane::INPUT_CONTINUOUS,
            Lane::DEFAULT,
            Lane::RETRY,
            Lane::TRANSITION,
            Lane::IDLE,
        ] {
            if self.contains(lane) {
                return lane;
            }
        }
        Lane::empty()
    }

    /// Numeric priority of the highest lane in this bitmask. `0` = highest,
    /// `u8::MAX` for an empty mask.
    pub fn priority(self) -> u8 {
        match self.highest() {
            Lane::SYNC => 0,
            Lane::INPUT_CONTINUOUS => 1,
            Lane::DEFAULT => 2,
            Lane::RETRY => 3,
            Lane::TRANSITION => 4,
            Lane::IDLE => 5,
            _ => u8::MAX,
        }
    }

    /// `true` if this mask includes any blocking lane.
    pub fn is_blocking(self) -> bool {
        self.intersects(Self::BLOCKING)
    }

    /// `true` if this mask includes any concurrent (yieldable) lane.
    pub fn is_concurrent(self) -> bool {
        self.intersects(Self::CONCURRENT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_ordering() {
        assert!(Lane::SYNC.priority() < Lane::DEFAULT.priority());
        assert!(Lane::DEFAULT.priority() < Lane::TRANSITION.priority());
        assert!(Lane::TRANSITION.priority() < Lane::IDLE.priority());
    }

    #[test]
    fn highest_picks_lowest_bit() {
        let m = Lane::DEFAULT | Lane::TRANSITION | Lane::IDLE;
        assert_eq!(m.highest(), Lane::DEFAULT);
    }

    #[test]
    fn blocking_vs_concurrent() {
        assert!(Lane::SYNC.is_blocking());
        assert!(Lane::DEFAULT.is_blocking());
        assert!(!Lane::TRANSITION.is_blocking());
        assert!(Lane::TRANSITION.is_concurrent());
        assert!(Lane::IDLE.is_concurrent());
    }

    #[test]
    fn blocking_concurrent_disjoint() {
        assert!(!Lane::BLOCKING.intersects(Lane::CONCURRENT));
    }
}
