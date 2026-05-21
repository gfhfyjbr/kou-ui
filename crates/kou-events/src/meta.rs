//! Common event metadata: bubbling flags, propagation/default state, timestamp.

use std::cell::Cell;

/// Metadata shared by every [`crate::DomEvent`] variant.
///
/// `propagation_stopped` and `default_prevented` use [`Cell`] so handlers can
/// call `stop_propagation()` / `prevent_default()` through a shared `&Event`
/// without taking `&mut self`.
#[derive(Clone, Debug, Default)]
pub struct EventMeta {
    pub bubbles: bool,
    pub cancelable: bool,
    pub propagation_stopped: Cell<bool>,
    pub default_prevented: Cell<bool>,
    /// Time of dispatch, in milliseconds (host-dependent epoch — typically
    /// `performance.now()` on web and process start on TUI/native).
    pub timestamp: f64,
}

impl EventMeta {
    pub fn new(bubbles: bool, cancelable: bool) -> Self {
        Self {
            bubbles,
            cancelable,
            propagation_stopped: Cell::new(false),
            default_prevented: Cell::new(false),
            timestamp: 0.0,
        }
    }
}

impl PartialEq for EventMeta {
    fn eq(&self, other: &Self) -> bool {
        self.bubbles == other.bubbles
            && self.cancelable == other.cancelable
            && self.propagation_stopped.get() == other.propagation_stopped.get()
            && self.default_prevented.get() == other.default_prevented.get()
            && self.timestamp.to_bits() == other.timestamp.to_bits()
    }
}
