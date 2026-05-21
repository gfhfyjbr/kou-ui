//! CSS Animation events.

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum AnimationKind {
    Start,
    End,
    Iteration,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnimationEvent<Id> {
    pub kind: AnimationKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub animation_name: String,
    pub elapsed_time: f64,
    pub pseudo_element: Option<String>,
}
