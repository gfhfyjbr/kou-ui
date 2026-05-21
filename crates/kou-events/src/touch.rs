//! Touch events — W3C Touch Events.

use crate::meta::EventMeta;
use crate::modifiers::Modifiers;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum TouchKind {
    Start,
    Move,
    End,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Touch {
    pub identifier: i64,
    pub client_x: f32,
    pub client_y: f32,
    pub page_x: f32,
    pub page_y: f32,
    pub screen_x: f32,
    pub screen_y: f32,
    pub radius_x: f32,
    pub radius_y: f32,
    pub rotation_angle: f32,
    pub force: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TouchEvent<Id> {
    pub kind: TouchKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub touches: Vec<Touch>,
    pub target_touches: Vec<Touch>,
    pub changed_touches: Vec<Touch>,
    pub modifiers: Modifiers,
}
