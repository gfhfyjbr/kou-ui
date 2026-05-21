//! kou-specific lifecycle events: `Mounted` / `Unmounted`.

use crate::meta::EventMeta;

#[derive(Clone, Debug, PartialEq)]
pub struct MountedEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
}
