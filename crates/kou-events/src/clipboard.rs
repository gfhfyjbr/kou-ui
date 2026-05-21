//! Clipboard events — W3C Clipboard API.

use crate::drag::DataTransfer;
use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum ClipboardKind {
    Copy,
    Cut,
    Paste,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipboardEvent<Id> {
    pub kind: ClipboardKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub data_transfer: Option<DataTransfer>,
}
