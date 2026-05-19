//! Unified event payload types for kou.
//!
//! Every renderer (TUI/Web/Native) synthesizes the same [`DomEvent`] variants
//! from its native input, so `on_click` works identically on every host.
//!
//! Event payloads carry a generic node id (`Id`) — the host's identifier for
//! the event target. `kou-core` then maps it back to a fiber and invokes the
//! attached listener.

#![deny(missing_debug_implementations)]

use core::fmt;

use bitflags::bitflags;

/// A unified event delivered from a renderer into the core.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum DomEvent<Id> {
    Pointer(PointerEvent<Id>),
    Click(ClickEvent<Id>),
    Keyboard(KeyboardEvent<Id>),
    Input(InputEvent<Id>),
    Focus(FocusEvent<Id>),
    Scroll(ScrollEvent<Id>),
}

impl<Id: Copy> DomEvent<Id> {
    pub fn target(&self) -> Id {
        match self {
            DomEvent::Pointer(e) => e.target,
            DomEvent::Click(e) => e.target,
            DomEvent::Keyboard(e) => e.target,
            DomEvent::Input(e) => e.target,
            DomEvent::Focus(e) => e.target,
            DomEvent::Scroll(e) => e.target,
        }
    }

    pub fn kind(&self) -> EventKind {
        match self {
            DomEvent::Pointer(e) => match e.kind {
                PointerKind::Down => EventKind::PointerDown,
                PointerKind::Up => EventKind::PointerUp,
                PointerKind::Move => EventKind::PointerMove,
                PointerKind::Enter => EventKind::PointerEnter,
                PointerKind::Leave => EventKind::PointerLeave,
            },
            DomEvent::Click(_) => EventKind::Click,
            DomEvent::Keyboard(e) => match e.kind {
                KeyKind::Down => EventKind::KeyDown,
                KeyKind::Up => EventKind::KeyUp,
            },
            DomEvent::Input(_) => EventKind::Input,
            DomEvent::Focus(e) => match e.kind {
                FocusKind::Focus => EventKind::Focus,
                FocusKind::Blur => EventKind::Blur,
            },
            DomEvent::Scroll(_) => EventKind::Scroll,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PointerEvent<Id> {
    pub kind: PointerKind,
    pub target: Id,
    pub pos: (f32, f32),
    pub button: MouseButton,
    pub modifiers: Modifiers,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClickEvent<Id> {
    pub target: Id,
    pub button: MouseButton,
    pub modifiers: Modifiers,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardEvent<Id> {
    pub kind: KeyKind,
    pub target: Id,
    pub key: Key,
    pub modifiers: Modifiers,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InputEvent<Id> {
    pub target: Id,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FocusEvent<Id> {
    pub kind: FocusKind,
    pub target: Id,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScrollEvent<Id> {
    pub target: Id,
    pub delta: (f32, f32),
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum PointerKind {
    Down,
    Up,
    Move,
    Enter,
    Leave,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum KeyKind {
    Down,
    Up,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum FocusKind {
    Focus,
    Blur,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Other(u8),
}

bitflags! {
    /// Keyboard modifier state during an event.
    #[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
    pub struct Modifiers: u8 {
        const SHIFT = 1 << 0;
        const CTRL  = 1 << 1;
        const ALT   = 1 << 2;
        const META  = 1 << 3;
    }
}

/// Logical key — platform-independent representation.
#[derive(Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum Key {
    Char(char),
    Enter,
    Tab,
    Backspace,
    Delete,
    Escape,
    Space,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Function(u8),
    Unknown(String),
}

/// Discriminant of [`DomEvent`] kinds — used to attach/detach listeners on
/// host nodes.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
#[non_exhaustive]
pub enum EventKind {
    PointerDown,
    PointerUp,
    PointerMove,
    PointerEnter,
    PointerLeave,
    Click,
    KeyDown,
    KeyUp,
    Input,
    Focus,
    Blur,
    Scroll,
}

impl fmt::Display for EventKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            EventKind::PointerDown => "pointerdown",
            EventKind::PointerUp => "pointerup",
            EventKind::PointerMove => "pointermove",
            EventKind::PointerEnter => "pointerenter",
            EventKind::PointerLeave => "pointerleave",
            EventKind::Click => "click",
            EventKind::KeyDown => "keydown",
            EventKind::KeyUp => "keyup",
            EventKind::Input => "input",
            EventKind::Focus => "focus",
            EventKind::Blur => "blur",
            EventKind::Scroll => "scroll",
        };
        f.write_str(s)
    }
}
