//! Pointer events — W3C Pointer Events Level 3.

use crate::meta::EventMeta;
use crate::modifiers::{ButtonsBitmap, Modifiers};
use crate::mouse::MouseButton;

/// Discriminant of a [`PointerEvent`].
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum PointerKind {
    Down,
    Up,
    Move,
    Enter,
    Leave,
    Over,
    Out,
    Cancel,
    GotCapture,
    LostCapture,
    RawUpdate,
}

/// Type of input device behind a pointer event.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum PointerType {
    Mouse,
    Pen,
    Touch,
    Unknown,
}

/// Pointer-event payload (W3C Pointer Events Level 3).
#[derive(Clone, Debug, PartialEq)]
pub struct PointerEvent<Id> {
    pub kind: PointerKind,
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

    pub pointer_id: i32,
    pub pointer_type: PointerType,
    pub is_primary: bool,
    pub width: f32,
    pub height: f32,
    pub pressure: f32,
    pub tangential_pressure: f32,
    pub tilt_x: f32,
    pub tilt_y: f32,
    pub twist: f32,
    pub altitude_angle: f32,
    pub azimuth_angle: f32,

    pub button: MouseButton,
    pub buttons: ButtonsBitmap,
    pub modifiers: Modifiers,

    /// Legacy single coordinate pair — equal to `(client_x, client_y)`.
    ///
    /// Kept for backwards compatibility with renderers and call-sites that
    /// only carry one coordinate. New code should read `client_x`/`client_y`
    /// (or `page_x/y`, `screen_x/y`, `offset_x/y`) directly.
    #[deprecated(note = "Use client_x/client_y instead")]
    pub pos: (f32, f32),
}

impl<Id: Copy> PointerEvent<Id> {
    /// Minimal constructor used by renderers that only have a single
    /// coordinate pair (e.g. TUI). Every extra axis is initialized from
    /// `client_pos`, the rest of the pointer state is set to physically
    /// reasonable defaults (mouse, primary, pressure = 0.5 on Down/Up).
    pub fn new_minimal(
        kind: PointerKind,
        target: Id,
        client_pos: (f32, f32),
        button: MouseButton,
        modifiers: Modifiers,
    ) -> Self {
        let (cx, cy) = client_pos;
        let pressure = match kind {
            PointerKind::Down | PointerKind::Up => 0.5,
            _ => 0.0,
        };
        #[allow(deprecated)]
        Self {
            kind,
            target,
            current_target: target,
            meta: EventMeta::default(),
            client_x: cx,
            client_y: cy,
            page_x: cx,
            page_y: cy,
            screen_x: cx,
            screen_y: cy,
            offset_x: 0.0,
            offset_y: 0.0,
            movement_x: 0.0,
            movement_y: 0.0,
            pointer_id: 1,
            pointer_type: PointerType::Mouse,
            is_primary: true,
            width: 1.0,
            height: 1.0,
            pressure,
            tangential_pressure: 0.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            twist: 0.0,
            altitude_angle: 0.0,
            azimuth_angle: 0.0,
            button,
            buttons: ButtonsBitmap::empty(),
            modifiers,
            pos: client_pos,
        }
    }
}
