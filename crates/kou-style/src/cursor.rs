//! `cursor:` + pointer / interaction enums.

use bitflags::bitflags;

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Cursor {
    #[default]
    Auto,
    Default,
    None,
    ContextMenu,
    Help,
    Pointer,
    Progress,
    Wait,
    Cell,
    Crosshair,
    Text,
    VerticalText,
    Alias,
    Copy,
    Move,
    NoDrop,
    NotAllowed,
    Grab,
    Grabbing,
    AllScroll,
    ColResize,
    RowResize,
    NResize,
    EResize,
    SResize,
    WResize,
    NEResize,
    NWResize,
    SEResize,
    SWResize,
    EWResize,
    NSResize,
    NESWResize,
    NWSEResize,
    ZoomIn,
    ZoomOut,
    Url {
        url: String,
        x: i32,
        y: i32,
        fallback: Box<Cursor>,
    },
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum PointerEventsMode {
    #[default]
    Auto,
    None,
    VisiblePainted,
    VisibleFill,
    VisibleStroke,
    Visible,
    Painted,
    Fill,
    Stroke,
    All,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum UserSelect {
    #[default]
    Auto,
    Text,
    None,
    All,
    Contain,
    Element,
}

bitflags! {
    #[derive(Copy, Clone, Debug, PartialEq, Default)]
    pub struct TouchActionFlags: u16 {
        const AUTO         = 1 << 0;
        const NONE         = 1 << 1;
        const PAN_X        = 1 << 2;
        const PAN_LEFT     = 1 << 3;
        const PAN_RIGHT    = 1 << 4;
        const PAN_Y        = 1 << 5;
        const PAN_UP       = 1 << 6;
        const PAN_DOWN     = 1 << 7;
        const PINCH_ZOOM   = 1 << 8;
        const MANIPULATION = 1 << 9;
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TouchAction {
    pub flags: TouchActionFlags,
}
