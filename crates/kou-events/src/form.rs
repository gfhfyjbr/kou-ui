//! Form events — submit, reset, invalid, formdata.

use crate::drag::FileHandle;
use crate::meta::EventMeta;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum FormKind {
    Submit,
    Reset,
    Invalid,
    FormData,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FormDataValue {
    String(String),
    File(FileHandle),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct FormDataMap {
    pub entries: Vec<(String, FormDataValue)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FormEvent<Id> {
    pub kind: FormKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub form_data: Option<FormDataMap>,
    pub submitter: Option<Id>,
}
