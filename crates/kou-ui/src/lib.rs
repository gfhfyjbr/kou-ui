//! kou-ui — React-like UI framework for Rust.
//!
//! This is the user-facing facade. Pick a renderer with a feature flag (the
//! `tui` renderer is on by default), then call `kou_ui::tui::launch(app)` (or
//! the analogous entry point for your target).

#![deny(missing_debug_implementations)]

pub use kou_core::{
    // Phase 1.5 additions.
    AriaAttributes,
    AriaCurrent,
    AriaHasPopup,
    AriaInvalid,
    AriaLive,
    AriaOrientation,
    AriaSort,
    AriaTristate,
    // Original surface — preserved verbatim.
    ComponentElement,
    Element,
    ElementBuilder,
    ErrorInfo,
    EventHandler,
    HostElement,
    IntoElement,
    // Phase 3 — concurrent / scheduler.
    Lane,
    NoOpRenderer,
    NodeRef,
    PortalTarget,
    Reconciler,
    Role,
    RuntimeHandle,
    SchedulerCallback,
    SchedulerRuntime,
    SyncRuntime,
    TransitionGuard,
    ValidityState,
    WorkBudget,
    // Common new tag helpers.
    a,
    audio,
    button,
    comment,
    component,
    current_lane,
    custom,
    dialog,
    div,
    fieldset,
    footer,
    form,
    fragment,
    h1,
    h2,
    h3,
    h4,
    h5,
    h6,
    header,
    iframe,
    img,
    input,
    label,
    legend,
    li,
    main_,
    nav,
    ol,
    option,
    p,
    portal,
    progress,
    provide,
    section,
    select,
    span,
    table,
    tbody,
    td,
    text,
    textarea,
    th,
    thead,
    tr,
    ul,
    video,
    with_lane,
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

/// One-stop shop for the common imports — bring it in with `use kou_ui::prelude::*`.
pub mod prelude {
    pub use crate::events::{DomEvent, EventKind, Key, KeyKind, Modifiers, MouseButton};
    pub use crate::style::{Color, Dimension, Style};
    pub use crate::{
        // ARIA — the trait is the entry point; the rest stays one `use`
        // away if needed.
        AriaAttributes,
        Element,
        ElementBuilder,
        IntoElement,
        NodeRef,
        Role,
        // Common new tag helpers.
        a,
        // Original tag helpers.
        button,
        // Phase 1.5 framework helpers.
        comment,
        component,
        custom,
        dialog,
        div,
        footer,
        form,
        fragment,
        h1,
        h2,
        h3,
        h4,
        h5,
        h6,
        header,
        img,
        input,
        label,
        li,
        main_,
        nav,
        ol,
        option,
        p,
        portal,
        provide,
        section,
        select,
        span,
        table,
        tbody,
        td,
        text,
        textarea,
        th,
        thead,
        tr,
        ul,
    };
    pub use kou_hooks::{
        AsyncValue, Ref, Setter, StartTransition, State, SuspenseScope, suspense,
        use_animation_frame, use_animation_frame_when, use_async_value, use_context,
        use_deferred_value, use_effect, use_interval, use_memo, use_ref, use_state,
        use_suspense_resource, use_timeout, use_transition,
    };
    pub use kou_signals::{Computed, Signal, computed, use_signal};
    // Scheduler primitives are surface-level enough to make the prelude.
    pub use crate::{Lane, WorkBudget, current_lane, with_lane};
}
