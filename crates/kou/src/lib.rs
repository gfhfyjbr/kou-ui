//! kou — React-like UI framework for Rust.
//!
//! This is the user-facing facade. Pick a renderer with a feature flag (the
//! `tui` renderer is on by default), then call `kou::tui::launch(app)` (or the
//! analogous entry point for your target).

#![deny(missing_debug_implementations)]

pub use kou_core::{
    Element, ElementBuilder, EventHandler, IntoElement, NoOpRenderer, Reconciler, RuntimeHandle,
    button, component, div, input, provide, span, text,
};
pub use kou_events as events;
pub use kou_renderer as renderer;
pub use kou_style as style;

pub use kou_hooks as hooks;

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
        Element, ElementBuilder, IntoElement, button, component, div, input, provide, span, text,
    };
    pub use kou_hooks::{
        Ref, Setter, State, use_context, use_effect, use_memo, use_ref, use_state,
    };
}
