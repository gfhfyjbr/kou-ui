//! Focus events — W3C UI Events `FocusEvent`.

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum FocusKind {
    Focus,
    Blur,
    FocusIn,
    FocusOut,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FocusEvent<Id> {
    pub kind: FocusKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub related_target: Option<Id>,
}

impl<Id: Copy> FocusEvent<Id> {
    pub fn new_minimal(kind: FocusKind, target: Id) -> Self {
        Self {
            kind,
            target,
            current_target: target,
            meta: EventMeta::default(),
            related_target: None,
        }
    }
}
