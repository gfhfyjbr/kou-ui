//! Drag & Drop events — HTML5 Drag and Drop API.

use crate::meta::EventMeta;
use crate::modifiers::Modifiers;
use crate::mouse::MouseButton;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum DragKind {
    Start,
    Drag,
    End,
    Enter,
    Over,
    Leave,
    Drop,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum DropEffect {
    #[default]
    None,
    Copy,
    Link,
    Move,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum EffectAllowed {
    #[default]
    None,
    Copy,
    CopyLink,
    CopyMove,
    Link,
    LinkMove,
    Move,
    All,
    Uninitialized,
}

/// Lightweight file descriptor — real file bytes are accessed out of band on
/// hosts that support them (typically via `AttrValue::Any` on web).
#[derive(Clone, Debug, PartialEq)]
pub struct FileHandle {
    pub name: String,
    pub size: u64,
    pub mime_type: String,
    pub last_modified: f64,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct DataTransfer {
    pub drop_effect: DropEffect,
    pub effect_allowed: EffectAllowed,
    pub types: Vec<String>,
    pub files: Vec<FileHandle>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DragEvent<Id> {
    pub kind: DragKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub client_x: f32,
    pub client_y: f32,
    pub data_transfer: DataTransfer,
    pub button: MouseButton,
    pub modifiers: Modifiers,
}
