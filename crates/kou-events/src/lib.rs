//! Unified event payload types for kou-ui.
//!
//! Every renderer (TUI/Web/Native) synthesizes the same [`DomEvent`] variants
//! from its native input, so `on_click` works identically on every host.
//!
//! Event payloads carry a generic node id (`Id`) — the host's identifier for
//! the event target. `kou-core` then maps it back to a fiber and invokes the
//! attached listener.
//!
//! ## Module map
//!
//! - [`kind`] — the [`EventKind`] discriminant used to attach/detach listeners.
//! - [`meta`] — [`EventMeta`] (bubbling / propagation / default-prevented flags).
//! - [`dom_event`] — the top-level [`DomEvent`] enum.
//! - Per-category payloads: [`pointer`], [`mouse`], [`wheel`], [`touch`],
//!   [`keyboard`], [`input`], [`composition`], [`form`], [`focus`], [`scroll`],
//!   [`clipboard`], [`drag`], [`selection`], [`animation`], [`transition`],
//!   [`toggle`], [`media`], [`resource`], [`window`], [`mounted`], [`custom`],
//!   [`click`].
//! - [`modifiers`] — keyboard modifier and button bitmaps.
//! - [`listener`] — `addEventListener`-style options.
//! - [`converter`] — `EventConverter` trait for renderer-side translation.

#![deny(missing_debug_implementations)]

pub mod animation;
pub mod click;
pub mod clipboard;
pub mod composition;
pub mod converter;
pub mod custom;
pub mod dom_event;
pub mod drag;
pub mod focus;
pub mod form;
pub mod input;
pub mod keyboard;
pub mod kind;
pub mod listener;
pub mod media;
pub mod meta;
pub mod modifiers;
pub mod mounted;
pub mod mouse;
pub mod pointer;
pub mod resource;
pub mod scroll;
pub mod selection;
pub mod toggle;
pub mod touch;
pub mod transition;
pub mod wheel;
pub mod window;

// ── Flat re-exports — keep existing call-sites working without renaming. ──

pub use animation::{AnimationEvent, AnimationKind};
pub use click::{ClickEvent, ClickPhase};
pub use clipboard::{ClipboardEvent, ClipboardKind};
pub use composition::{CompositionEvent, CompositionKind};
pub use converter::EventConverter;
pub use custom::{CustomEvent, ErasedValue};
pub use dom_event::DomEvent;
pub use drag::{DataTransfer, DragEvent, DragKind, DropEffect, EffectAllowed, FileHandle};
pub use focus::{FocusEvent, FocusKind};
pub use form::{FormDataMap, FormDataValue, FormEvent, FormKind};
pub use input::{BeforeInputEvent, ChangeEvent, InputEvent, InputType};
pub use keyboard::{Key, KeyCode, KeyKind, KeyLocation, KeyboardEvent};
pub use kind::EventKind;
pub use listener::ListenerOptions;
pub use media::{MediaEvent, MediaKind};
pub use meta::EventMeta;
pub use modifiers::{ButtonsBitmap, Modifiers};
pub use mounted::MountedEvent;
pub use mouse::{MouseButton, MouseEvent, MouseKind};
pub use pointer::{PointerEvent, PointerKind, PointerType};
pub use resource::{ResourceEvent, ResourceKind};
pub use scroll::ScrollEvent;
pub use selection::{SelectionEvent, SelectionKind};
pub use toggle::{ToggleEvent, ToggleKind};
pub use touch::{Touch, TouchEvent, TouchKind};
pub use transition::{TransitionEvent, TransitionKind};
pub use wheel::{DeltaMode, WheelEvent};
pub use window::{WindowEvent, WindowKind};
