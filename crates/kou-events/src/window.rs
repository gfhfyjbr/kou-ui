//! Window-level events. These don't carry a host node id.

use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum WindowKind {
    Resize,
    BeforeUnload,
    HashChange,
    PopState,
    Online,
    Offline,
    VisibilityChange,
    PageShow,
    PageHide,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowEvent {
    pub kind: WindowKind,
    pub meta: EventMeta,
    pub width: f32,
    pub height: f32,
    pub url: Option<String>,
}

impl WindowEvent {
    pub fn new_minimal(kind: WindowKind) -> Self {
        Self {
            kind,
            meta: EventMeta::default(),
            width: 0.0,
            height: 0.0,
            url: None,
        }
    }
}
