//! Selection events — W3C Selection API.

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum SelectionKind {
    Select,
    SelectStart,
    SelectionChange,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SelectionEvent<Id> {
    pub kind: SelectionKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
}
