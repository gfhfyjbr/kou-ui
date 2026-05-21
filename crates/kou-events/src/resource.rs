//! Resource-loading events (`load`, `error`, `abort`, `loadend`).

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum ResourceKind {
    Load,
    LoadEnd,
    Error,
    Abort,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResourceEvent<Id> {
    pub kind: ResourceKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub message: Option<String>,
}
