//! Wheel events — W3C UI Events `WheelEvent`.

use crate::meta::EventMeta;
use crate::modifiers::Modifiers;

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum DeltaMode {
    #[default]
    Pixel,
    Line,
    Page,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WheelEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub delta_x: f64,
    pub delta_y: f64,
    pub delta_z: f64,
    pub delta_mode: DeltaMode,
    pub client_x: f32,
    pub client_y: f32,
    pub modifiers: Modifiers,
}

impl<Id: Copy> WheelEvent<Id> {
    pub fn new_minimal(target: Id, delta_x: f64, delta_y: f64, modifiers: Modifiers) -> Self {
        Self {
            target,
            current_target: target,
            meta: EventMeta::default(),
            delta_x,
            delta_y,
            delta_z: 0.0,
            delta_mode: DeltaMode::Pixel,
            client_x: 0.0,
            client_y: 0.0,
            modifiers,
        }
    }
}
