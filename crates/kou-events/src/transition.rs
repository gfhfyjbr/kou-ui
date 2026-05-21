//! CSS Transition events.

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum TransitionKind {
    Run,
    Start,
    End,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransitionEvent<Id> {
    pub kind: TransitionKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub property_name: String,
    pub elapsed_time: f64,
    pub pseudo_element: Option<String>,
}
