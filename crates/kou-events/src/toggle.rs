//! Toggle / dialog / popover events.

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum ToggleKind {
    Toggle,
    BeforeToggle,
    Close,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToggleEvent<Id> {
    pub kind: ToggleKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub old_state: Option<String>,
    pub new_state: Option<String>,
}
