//! `InputEvent`, `BeforeInputEvent`, `ChangeEvent`.

use crate::meta::EventMeta;

/// W3C UI Events Level 2 `InputEvent.inputType`.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum InputType {
    InsertText,
    InsertReplacementText,
    InsertLineBreak,
    InsertParagraph,
    InsertFromPaste,
    InsertFromDrop,
    InsertCompositionText,
    DeleteContentBackward,
    DeleteContentForward,
    DeleteByCut,
    DeleteByDrag,
    DeleteWordBackward,
    DeleteWordForward,
    DeleteSoftLineBackward,
    DeleteHardLineBackward,
    DeleteEntireSoftLine,
    FormatBold,
    FormatItalic,
    FormatUnderline,
    FormatStrikeThrough,
    FormatSuperscript,
    FormatSubscript,
    FormatJustifyFull,
    FormatJustifyCenter,
    FormatJustifyRight,
    FormatJustifyLeft,
    FormatIndent,
    FormatOutdent,
    FormatRemove,
    HistoryUndo,
    HistoryRedo,
    #[default]
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InputEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub value: String,
    pub data: Option<String>,
    pub input_type: InputType,
    pub is_composing: bool,
}

impl<Id: Copy> InputEvent<Id> {
    pub fn new_minimal(target: Id, value: String) -> Self {
        Self {
            target,
            current_target: target,
            meta: EventMeta::default(),
            value,
            data: None,
            input_type: InputType::Unknown,
            is_composing: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeforeInputEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub data: Option<String>,
    pub input_type: InputType,
    pub is_composing: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChangeEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub value: String,
}
