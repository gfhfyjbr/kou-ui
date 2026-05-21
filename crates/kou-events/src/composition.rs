//! IME composition events — W3C UI Events `CompositionEvent`.

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum CompositionKind {
    Start,
    Update,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompositionEvent<Id> {
    pub kind: CompositionKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub data: String,
}
