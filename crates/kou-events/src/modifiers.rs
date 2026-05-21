//! Keyboard modifier and mouse-button bitmaps.

use bitflags::bitflags;

bitflags! {
    /// Keyboard modifier state during an event.
    ///
    /// `u16` (not `u8`) to fit the full W3C UI Events modifier list including
    /// `AltGraph`, `CapsLock`, `NumLock`, `ScrollLock`, `Fn`, `Symbol`,
    /// `Hyper`, `Super`.
    #[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Hash)]
    pub struct Modifiers: u16 {
        const SHIFT       = 1 << 0;
        const CTRL        = 1 << 1;
        const ALT         = 1 << 2;
        const META        = 1 << 3;
        const ALT_GRAPH   = 1 << 4;
        const CAPS_LOCK   = 1 << 5;
        const NUM_LOCK    = 1 << 6;
        const SCROLL_LOCK = 1 << 7;
        const FN          = 1 << 8;
        const SYMBOL      = 1 << 9;
        const HYPER       = 1 << 10;
        const SUPER       = 1 << 11;
    }
}

bitflags! {
    /// Bitmap of currently pressed mouse / pen buttons (W3C UI Events
    /// `MouseEvent.buttons`).
    #[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Hash)]
    pub struct ButtonsBitmap: u8 {
        const LEFT    = 1 << 0;
        const RIGHT   = 1 << 1;
        const MIDDLE  = 1 << 2;
        const BACK    = 1 << 3;
        const FORWARD = 1 << 4;
        const ERASER  = 1 << 5;
    }
}
