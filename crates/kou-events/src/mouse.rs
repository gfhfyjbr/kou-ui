//! Mouse button enum and legacy mouse-event payload.

use crate::meta::EventMeta;
use crate::modifiers::{ButtonsBitmap, Modifiers};

/// Mouse button identifier.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Eraser,
    Other(u8),
}

/// Discriminant of a legacy [`MouseEvent`] (separate from `PointerEvent`).
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum MouseKind {
    Down,
    Up,
    Move,
    Enter,
    Leave,
    Over,
    Out,
    ContextMenu,
    AuxClick,
    DblClick,
}

/// Legacy DOM `MouseEvent` payload (kept distinct from `PointerEvent` so
/// hosts that emit both can be precise about origin).
#[derive(Clone, Debug, PartialEq)]
pub struct MouseEvent<Id> {
    pub kind: MouseKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,

    pub client_x: f32,
    pub client_y: f32,
    pub page_x: f32,
    pub page_y: f32,
    pub screen_x: f32,
    pub screen_y: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub movement_x: f32,
    pub movement_y: f32,

    pub button: MouseButton,
    pub buttons: ButtonsBitmap,
    pub modifiers: Modifiers,
    pub related_target: Option<Id>,
}

impl<Id: Copy> MouseEvent<Id> {
    /// Minimal constructor — all coordinate axes set to `0.0`, no related
    /// target, default `EventMeta`. Use this from renderers that only have a
    /// single coordinate pair.
    pub fn new_minimal(
        kind: MouseKind,
        target: Id,
        client_pos: (f32, f32),
        button: MouseButton,
        modifiers: Modifiers,
    ) -> Self {
        Self {
            kind,
            target,
            current_target: target,
            meta: EventMeta::default(),
            client_x: client_pos.0,
            client_y: client_pos.1,
            page_x: client_pos.0,
            page_y: client_pos.1,
            screen_x: client_pos.0,
            screen_y: client_pos.1,
            offset_x: 0.0,
            offset_y: 0.0,
            movement_x: 0.0,
            movement_y: 0.0,
            button,
            buttons: ButtonsBitmap::empty(),
            modifiers,
            related_target: None,
        }
    }
}
