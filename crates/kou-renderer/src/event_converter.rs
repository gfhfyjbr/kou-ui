//! Placeholder for renderer-agnostic event conversion.
//!
//! The full `EventConverter` trait — which lowers raw host events (winit, web,
//! crossterm, …) into [`kou_events::DomEvent`] — will live in `kou-events`
//! once Phase 0.5 part 2 lands. This module exists so other crates can already
//! reference the path during the foundation refactor.
