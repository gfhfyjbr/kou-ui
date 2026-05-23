//! Keyboard events — W3C UI Events `KeyboardEvent`.

use crate::meta::EventMeta;
use crate::modifiers::Modifiers;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum KeyKind {
    Down,
    Up,
}

/// Physical location of a key on the keyboard (W3C UI Events `KeyboardEvent.location`).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum KeyLocation {
    #[default]
    Standard,
    Left,
    Right,
    Numpad,
}

/// Logical key — platform-independent representation following the W3C UI
/// Events `KeyboardEvent.key` named values.
#[derive(Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum Key {
    // Printable
    Char(char),

    // Whitespace
    Enter,
    Tab,
    Space,
    Backspace,
    Delete,

    // Modifier keys (when seen as keys themselves)
    Shift,
    Control,
    Alt,
    Meta,
    AltGraph,
    CapsLock,
    NumLock,
    ScrollLock,
    Fn,
    FnLock,
    Hyper,
    Super,
    Symbol,
    SymbolLock,

    // Navigation
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Clear,

    // Editing & UI
    Escape,
    ContextMenu,
    Pause,
    PrintScreen,
    Help,
    Cancel,
    Select,
    Find,
    Again,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,

    // IME
    Compose,
    Convert,
    NonConvert,
    ModeChange,
    Process,
    DeadKey(char),

    // Function keys F1..F35
    Function(u8),

    // Numpad
    Numpad(u8),
    NumpadAdd,
    NumpadSubtract,
    NumpadMultiply,
    NumpadDivide,
    NumpadDecimal,
    NumpadEnter,
    NumpadEqual,
    NumpadComma,

    // Media
    MediaPlayPause,
    MediaStop,
    MediaTrackNext,
    MediaTrackPrevious,
    AudioVolumeUp,
    AudioVolumeDown,
    AudioVolumeMute,

    // Browser
    BrowserBack,
    BrowserForward,
    BrowserRefresh,
    BrowserHome,
    BrowserSearch,
    BrowserFavorites,
    BrowserStop,

    // Device
    BrightnessUp,
    BrightnessDown,
    Eject,
    Power,
    PowerOff,
    WakeUp,
    Sleep,

    // Fallback
    Unidentified,
    Unknown(String),
}

/// Physical key (W3C UI Events `KeyboardEvent.code`).
#[derive(Clone, Eq, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum KeyCode {
    // Letters
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,

    // Digits
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,

    // F-keys
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,

    // Numpad
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadSubtract,
    NumpadMultiply,
    NumpadDivide,
    NumpadDecimal,
    NumpadEnter,
    NumpadEqual,
    NumpadComma,

    // Modifiers
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
    AltLeft,
    AltRight,
    MetaLeft,
    MetaRight,

    // Arrows
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,

    // Punctuation
    Backquote,
    Backslash,
    BracketLeft,
    BracketRight,
    Comma,
    Equal,
    Minus,
    Period,
    Quote,
    Semicolon,
    Slash,

    // Whitespace / control
    Space,
    Tab,
    Enter,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    CapsLock,
    NumLock,
    ScrollLock,

    // Media
    AudioVolumeUp,
    AudioVolumeDown,
    AudioVolumeMute,
    MediaPlayPause,
    MediaStop,
    MediaTrackNext,
    MediaTrackPrevious,

    #[default]
    Unidentified,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardEvent<Id> {
    pub kind: KeyKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub key: Key,
    pub code: KeyCode,
    pub location: KeyLocation,
    pub repeat: bool,
    pub is_composing: bool,
    pub modifiers: Modifiers,
}

impl<Id: Copy> KeyboardEvent<Id> {
    /// Minimal constructor for renderers that don't supply a physical
    /// `code` / `location` / repeat info.
    pub fn new_minimal(kind: KeyKind, target: Id, key: Key, modifiers: Modifiers) -> Self {
        Self {
            kind,
            target,
            current_target: target,
            meta: EventMeta::default(),
            key,
            code: KeyCode::Unidentified,
            location: KeyLocation::Standard,
            repeat: false,
            is_composing: false,
            modifiers,
        }
    }
}
