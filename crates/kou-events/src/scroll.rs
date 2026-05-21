//! Scroll events.

use crate::meta::EventMeta;

#[derive(Clone, Debug, PartialEq)]
pub struct ScrollEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub delta: (f32, f32),
}

impl<Id: Copy> ScrollEvent<Id> {
    pub fn new_minimal(target: Id, delta: (f32, f32)) -> Self {
        Self {
            target,
            current_target: target,
            meta: EventMeta::default(),
            delta,
        }
    }
}
