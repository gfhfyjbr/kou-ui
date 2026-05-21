//! User-defined custom events with type-erased detail payload.

use std::any::Any;
use std::fmt;
use std::rc::Rc;

use crate::meta::EventMeta;

/// Type-erased value carried by a [`CustomEvent::detail`].
///
/// Implemented automatically for every `T: Any + Debug + 'static`.
pub trait ErasedValue: Any + fmt::Debug {
    fn as_any(&self) -> &dyn Any;
}

impl<T: Any + fmt::Debug + 'static> ErasedValue for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Clone)]
pub struct CustomEvent<Id> {
    pub name: String,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub detail: Option<Rc<dyn ErasedValue>>,
}

impl<Id: fmt::Debug> fmt::Debug for CustomEvent<Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CustomEvent")
            .field("name", &self.name)
            .field("target", &self.target)
            .field("current_target", &self.current_target)
            .field("meta", &self.meta)
            .field("detail", &self.detail.as_ref().map(|_| "<erased>"))
            .finish()
    }
}

impl<Id: PartialEq> PartialEq for CustomEvent<Id> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.target == other.target
            && self.current_target == other.current_target
            && self.meta == other.meta
            && match (&self.detail, &other.detail) {
                (None, None) => true,
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                _ => false,
            }
    }
}
