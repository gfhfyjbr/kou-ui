//! The [`Renderer`] trait — implemented once per platform — plus the small
//! "live DOM"-flavoured value types it exposes for focus / scroll / form
//! validity operations.

use kou_events::DomEvent;

use crate::HostId;
use crate::mutation::Mutation;

/// Sink the renderer pushes synthesized events into. The reconciler hands a
/// fresh sink on every `poll_events` call.
pub trait EventSink {
    fn push(&mut self, event: DomEvent<HostId>);
}

impl EventSink for Vec<DomEvent<HostId>> {
    fn push(&mut self, event: DomEvent<HostId>) {
        Vec::push(self, event);
    }
}

/// Marker trait the framework uses for host-node identifiers when it needs
/// to abstract over `HostId` (Phase 6 will let renderers pick their own id
/// type). Today there's a single impl on `HostId`.
pub trait HostNodeId: Copy + Eq + std::hash::Hash + std::fmt::Debug + 'static {}

impl HostNodeId for HostId {}

/// A box on screen, in CSS pixels relative to the renderer's viewport.
#[derive(Copy, Clone, Debug, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Mirror of the DOM `ValidityState` interface — every flag corresponds to
/// one of the constraint-validation predicates from HTML §form-control.
#[derive(Copy, Clone, Debug, Default)]
pub struct ValidityState {
    pub value_missing: bool,
    pub type_mismatch: bool,
    pub pattern_mismatch: bool,
    pub too_long: bool,
    pub too_short: bool,
    pub range_underflow: bool,
    pub range_overflow: bool,
    pub step_mismatch: bool,
    pub bad_input: bool,
    pub custom_error: bool,
    pub valid: bool,
}

/// Scroll-animation style for [`Renderer::scroll_to`] /
/// [`Renderer::scroll_into_view`].
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum ScrollBehavior {
    #[default]
    Auto,
    Smooth,
    Instant,
}

/// Block / inline alignment for [`Renderer::scroll_into_view`].
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum ScrollAlign {
    #[default]
    Start,
    Center,
    End,
    Nearest,
}

/// Options for [`Renderer::scroll_into_view`].
#[derive(Copy, Clone, Debug, Default)]
pub struct ScrollIntoViewOptions {
    pub behavior: ScrollBehavior,
    pub block: ScrollAlign,
    pub inline: ScrollAlign,
}

/// Host platform self-identification — useful for selecting a code path
/// without resorting to feature flags.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum Platform {
    #[default]
    Unknown,
    Tui,
    Web,
    Native,
}

/// The renderer trait — implemented once per platform.
///
/// Only [`Renderer::set_root`], [`Renderer::apply_mutations`] and
/// [`Renderer::poll_events`] are required. Every other method ships with a
/// no-op or `unimplemented!` default so platforms can opt in incrementally.
pub trait Renderer: 'static {
    /// Tell the renderer about the id reserved for its root node. Called
    /// once by the reconciler before any mutations.
    fn set_root(&mut self, root: HostId);

    /// Apply a batch of mutations to the host tree.
    fn apply_mutations(&mut self, mutations: &[Mutation]);

    /// Drain pending host events.
    fn poll_events(&mut self, sink: &mut dyn EventSink);

    // ── Focus / form ───────────────────────────────────────────────────

    /// Move focus to `id`. Platforms that don't support focus management
    /// should leave this as the default `unimplemented!`.
    fn focus(&mut self, _id: HostId) {
        unimplemented!("focus not supported by this renderer")
    }

    /// Read the validity state of a form-associated element.
    fn validity_state(&self, _id: HostId) -> Option<ValidityState> {
        None
    }

    /// Set a custom validation message on a form-associated element.
    fn set_custom_validity(&mut self, _id: HostId, _message: &str) {}

    // ── Geometry ───────────────────────────────────────────────────────

    /// Bounding box of a node in viewport coordinates.
    fn bounding_rect(&self, _id: HostId) -> Option<Rect> {
        None
    }

    // ── Scroll ─────────────────────────────────────────────────────────

    fn scroll_to(&mut self, _id: HostId, _x: f64, _y: f64, _behavior: ScrollBehavior) {}

    fn scroll_into_view(&mut self, _id: HostId, _options: ScrollIntoViewOptions) {}

    // ── Pointer capture ────────────────────────────────────────────────

    fn set_pointer_capture(&mut self, _id: HostId, _pointer_id: i32) {}

    fn release_pointer_capture(&mut self, _id: HostId, _pointer_id: i32) {}

    // ── Text selection ─────────────────────────────────────────────────

    fn set_selection_range(&mut self, _id: HostId, _start: u32, _end: u32) {}

    // ── Lifecycle hints ────────────────────────────────────────────────

    /// Ask the host to repaint when convenient. Default is a no-op so
    /// renderers that paint synchronously can ignore it.
    fn request_redraw(&mut self) {}

    /// Self-identification — useful for picking a code path without
    /// resorting to feature flags. Defaults to [`Platform::Unknown`].
    fn platform(&self) -> Platform {
        Platform::Unknown
    }

    /// Whether the renderer routes all events through a single root
    /// listener (event delegation) or attaches per-node. Affects how
    /// `kou-core` emits `AttachListener` mutations.
    fn supports_delegation(&self) -> bool {
        false
    }

    /// Called by the reconciler **after** an event has finished bubbling
    /// if no listener invoked `prevent_default()`. This is the renderer's
    /// chance to apply the platform's "default action" — e.g. the TUI
    /// uses it to quit on a bare `Escape` key once the app's listeners
    /// have declined to handle it.
    ///
    /// Default: no-op. Web / native typically leave this alone because
    /// their underlying platforms run defaults on their own.
    fn on_unhandled_event(&mut self, _event: &DomEvent<HostId>) {}
}
