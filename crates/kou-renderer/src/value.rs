//! Typed attribute payload.
//!
//! [`AttrValue`] carries the right-hand side of an `name=value` pair on a host
//! element. Each variant maps to a concrete serialization rule:
//!
//! * [`AttrValue::Str`] — written as-is via `setAttribute`. The inner
//!   `Cow<'static, str>` is zero-copy for `&'static str` literals (which the
//!   builder API hands in for the common case) and falls back to `String` for
//!   user-supplied dynamic values.
//! * [`AttrValue::Bool`] — for the 27 boolean attributes defined by WHATWG
//!   (`disabled`, `checked`, `hidden`, …). `true` → present, `false` →
//!   absent (renderer must emit `RemoveAttribute`, not `="false"`).
//! * [`AttrValue::Int`] / [`AttrValue::Float`] — numeric coercions
//!   (`tabindex`, `min`, `max`, `aria-valuenow`, …).
//! * [`AttrValue::None`] — sentinel meaning *remove the attribute*. Lets the
//!   builder API thread `Option<T>` through without expanding the attr-list
//!   shape.
//! * [`AttrValue::Any`] — escape hatch for `FileList`, `JsValue`, `NodeRef`
//!   and anything else the renderer needs but the framework shouldn't have
//!   to know about. Compares by pointer identity (see [`PartialEq`] below).

use std::any::Any;
use std::borrow::Cow;
use std::fmt;
use std::rc::Rc;

/// Type-erased attribute payload used by [`AttrValue::Any`].
///
/// Implemented automatically for every `T: Any + Debug + 'static`, so calling
/// code rarely needs to touch this trait directly.
pub trait ErasedValue: Any + fmt::Debug {
    fn as_any(&self) -> &dyn Any;
}

impl<T> ErasedValue for T
where
    T: Any + fmt::Debug + 'static,
{
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Typed attribute payload.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum AttrValue {
    Str(Cow<'static, str>),
    Bool(bool),
    Int(i64),
    Float(f64),
    /// Sentinel meaning *remove the attribute* — renderer emits
    /// `Mutation::RemoveAttribute` instead of `SetAttribute`.
    None,
    /// Escape hatch for non-stringy host values (`FileList`, `JsValue`,
    /// `NodeRef`, …). Compared by `Rc` pointer identity.
    Any(Rc<dyn ErasedValue>),
}

impl PartialEq for AttrValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Str(a), Self::Str(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::None, Self::None) => true,
            (Self::Any(a), Self::Any(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

// ── conversions ────────────────────────────────────────────────────────────

impl From<&'static str> for AttrValue {
    fn from(s: &'static str) -> Self {
        AttrValue::Str(Cow::Borrowed(s))
    }
}

impl From<String> for AttrValue {
    fn from(s: String) -> Self {
        AttrValue::Str(Cow::Owned(s))
    }
}

impl From<Cow<'static, str>> for AttrValue {
    fn from(s: Cow<'static, str>) -> Self {
        AttrValue::Str(s)
    }
}

impl From<bool> for AttrValue {
    fn from(b: bool) -> Self {
        AttrValue::Bool(b)
    }
}

impl From<i32> for AttrValue {
    fn from(n: i32) -> Self {
        AttrValue::Int(n as i64)
    }
}

impl From<i64> for AttrValue {
    fn from(n: i64) -> Self {
        AttrValue::Int(n)
    }
}

impl From<u32> for AttrValue {
    fn from(n: u32) -> Self {
        AttrValue::Int(n as i64)
    }
}

impl From<usize> for AttrValue {
    fn from(n: usize) -> Self {
        // Truncates above i64::MAX on 128-bit targets — none exist today.
        AttrValue::Int(n as i64)
    }
}

impl From<f32> for AttrValue {
    fn from(x: f32) -> Self {
        AttrValue::Float(x as f64)
    }
}

impl From<f64> for AttrValue {
    fn from(x: f64) -> Self {
        AttrValue::Float(x)
    }
}

impl<T> From<Option<T>> for AttrValue
where
    T: Into<AttrValue>,
{
    fn from(opt: Option<T>) -> Self {
        match opt {
            Some(v) => v.into(),
            Option::None => AttrValue::None,
        }
    }
}
