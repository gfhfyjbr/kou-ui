//! Headless renderer for tests.
//!
//! Records every applied mutation; the test can then assert on the resulting
//! transcript or walk the simulated host tree.

use std::collections::VecDeque;

use kou_events::DomEvent;
use kou_renderer::{EventSink, HostId, Mutation, Renderer};

#[derive(Debug, Default)]
pub struct NoOpRenderer {
    pub root: HostId,
    pub mutations: Vec<Mutation>,
    pub events: VecDeque<DomEvent<HostId>>,
    /// Every event the reconciler reported as "unhandled" (no listener
    /// called `prevent_default`). Tests assert on this to verify the
    /// renderer's default-action path runs only when expected.
    pub unhandled_events: Vec<DomEvent<HostId>>,
}

impl NoOpRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inject an event to be consumed on the next [`Renderer::poll_events`].
    pub fn push_event(&mut self, event: DomEvent<HostId>) {
        self.events.push_back(event);
    }

    pub fn take_mutations(&mut self) -> Vec<Mutation> {
        std::mem::take(&mut self.mutations)
    }
}

impl Renderer for NoOpRenderer {
    fn set_root(&mut self, root: HostId) {
        self.root = root;
    }

    fn apply_mutations(&mut self, mutations: &[Mutation]) {
        self.mutations.extend_from_slice(mutations);
    }

    fn poll_events(&mut self, sink: &mut dyn EventSink) {
        while let Some(ev) = self.events.pop_front() {
            sink.push(ev);
        }
    }

    fn on_unhandled_event(&mut self, event: &DomEvent<HostId>) {
        self.unhandled_events.push(event.clone());
    }
}
