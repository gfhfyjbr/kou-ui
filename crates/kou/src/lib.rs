//! kou — React-like UI framework for Rust.
//!
//! This is the user-facing facade. Pick a renderer with a feature flag (the
//! `tui` renderer is on by default), then call `kou::tui::launch(app)` (or the
//! analogous entry point for your target).

#![deny(missing_debug_implementations)]

pub use kou_core::{
    // Original surface — preserved verbatim.
    Element, ElementBuilder, EventHandler, IntoElement, NoOpRenderer, Reconciler, RuntimeHandle,
    button, component, div, input, provide, span, text,
    // Phase 1.5 additions.
    AriaAttributes, AriaCurrent, AriaHasPopup, AriaInvalid, AriaLive, AriaOrientation, AriaSort,
    AriaTristate, ErrorInfo, HostElement, NodeRef, PortalTarget, Role, ValidityState,
    comment, custom, fragment, portal,
    // Common new tag helpers.
    a, audio, dialog, fieldset, form, h1, h2, h3, h4, h5, h6, header, footer, iframe, img, label,
    legend, li, main_, nav, ol, option, p, progress, section, select, table, tbody, td, textarea,
    th, thead, tr, ul, video,
    // Phase 3 — concurrent / scheduler.
    Lane, SchedulerCallback, SchedulerRuntime, SyncRuntime, TransitionGuard, WorkBudget,
    current_lane, with_lane,
};
pub use kou_events as events;
pub use kou_renderer as renderer;
pub use kou_style as style;

pub use kou_hooks as hooks;
pub use kou_signals as signals;

#[cfg(feature = "router")]
pub use kou_router as router;

#[cfg(feature = "tui")]
pub use kou_tui as tui;

#[cfg(feature = "web")]
pub use kou_web as web;

#[cfg(feature = "native")]
pub use kou_native as native;

/// One-stop shop for the common imports — bring it in with `use kou::prelude::*`.
pub mod prelude {
    pub use crate::events::{DomEvent, EventKind, Key, KeyKind, Modifiers, MouseButton};
    pub use crate::style::{Color, Dimension, Style};
    pub use crate::{
        Element, ElementBuilder, IntoElement, NodeRef,
        // Original tag helpers.
        button, component, div, input, provide, span, text,
        // Phase 1.5 framework helpers.
        comment, custom, fragment, portal,
        // ARIA — the trait is the entry point; the rest stays one `use`
        // away if needed.
        AriaAttributes, Role,
        // Common new tag helpers.
        a, dialog, form, h1, h2, h3, h4, h5, h6, header, footer, img, label, li, main_, nav, ol,
        option, p, section, select, table, tbody, td, textarea, th, thead, tr, ul,
    };
    pub use kou_hooks::{
        Ref, Setter, StartTransition, State, use_animation_frame_when, use_context,
        use_deferred_value, use_effect, use_memo, use_ref, use_state, use_transition,
    };
    pub use kou_signals::{Computed, Signal, computed, use_signal};
    // Scheduler primitives are surface-level enough to make the prelude.
    pub use crate::{Lane, WorkBudget, current_lane, with_lane};
}
