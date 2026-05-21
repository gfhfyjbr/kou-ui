//! Discriminant of a [`crate::DomEvent`] — used to attach/detach listeners
//! on host nodes.

use core::fmt;

/// Full set of event kinds the framework can attach a listener for.
///
/// Names match the camelCase HTML attribute form (`pointerdown`, `auxclick`,
/// `dblclick`, ...).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
#[non_exhaustive]
pub enum EventKind {
    // ── Pointer ──
    PointerDown,
    PointerUp,
    PointerMove,
    PointerEnter,
    PointerLeave,
    PointerOver,
    PointerOut,
    PointerCancel,
    GotPointerCapture,
    LostPointerCapture,
    PointerRawUpdate,

    // ── Mouse (legacy) ──
    MouseDown,
    MouseUp,
    MouseMove,
    MouseEnter,
    MouseLeave,
    MouseOver,
    MouseOut,
    Click,
    AuxClick,
    DblClick,
    ContextMenu,

    // ── Wheel ──
    Wheel,

    // ── Touch ──
    TouchStart,
    TouchMove,
    TouchEnd,
    TouchCancel,

    // ── Keyboard ──
    KeyDown,
    KeyUp,

    // ── Input / Composition ──
    BeforeInput,
    Input,
    Change,
    CompositionStart,
    CompositionUpdate,
    CompositionEnd,

    // ── Form ──
    Submit,
    Reset,
    Invalid,
    FormData,

    // ── Focus ──
    Focus,
    Blur,
    FocusIn,
    FocusOut,

    // ── Selection ──
    Select,
    SelectStart,
    SelectionChange,

    // ── Clipboard ──
    Copy,
    Cut,
    Paste,

    // ── Drag & Drop ──
    DragStart,
    Drag,
    DragEnd,
    DragEnter,
    DragOver,
    DragLeave,
    Drop,

    // ── Scroll ──
    Scroll,
    ScrollEnd,
    ScrollSnapChange,
    ScrollSnapChanging,

    // ── Animation ──
    AnimationStart,
    AnimationEnd,
    AnimationIteration,
    AnimationCancel,

    // ── Transition ──
    TransitionStart,
    TransitionRun,
    TransitionEnd,
    TransitionCancel,

    // ── Toggle / Dialog / Popover ──
    Toggle,
    BeforeToggle,
    Close,
    Cancel,

    // ── Media ──
    Play,
    Pause,
    Ended,
    Playing,
    Waiting,
    Stalled,
    Suspend,
    Seeking,
    Seeked,
    RateChange,
    VolumeChange,
    DurationChange,
    TimeUpdate,
    LoadStart,
    LoadedMetadata,
    LoadedData,
    CanPlay,
    CanPlayThrough,
    Progress,
    Emptied,
    MediaAbort,

    // ── Resource ──
    Load,
    LoadEnd,
    Error,
    Abort,

    // ── Window-level ──
    Resize,
    BeforeUnload,
    HashChange,
    PopState,
    Online,
    Offline,
    VisibilityChange,
    PageShow,
    PageHide,

    // ── Web components ──
    SlotChange,

    // ── kou-specific lifecycle ──
    Mounted,
    Unmounted,

    // ── Escape hatch ──
    Custom(&'static str),
}

impl EventKind {
    /// HTML/DOM event name (camelCase, lower case, e.g. `"pointerdown"`,
    /// `"auxclick"`, `"dblclick"`, `"mediaabort"` → `"abort"` on media).
    pub const fn name(self) -> &'static str {
        match self {
            EventKind::PointerDown => "pointerdown",
            EventKind::PointerUp => "pointerup",
            EventKind::PointerMove => "pointermove",
            EventKind::PointerEnter => "pointerenter",
            EventKind::PointerLeave => "pointerleave",
            EventKind::PointerOver => "pointerover",
            EventKind::PointerOut => "pointerout",
            EventKind::PointerCancel => "pointercancel",
            EventKind::GotPointerCapture => "gotpointercapture",
            EventKind::LostPointerCapture => "lostpointercapture",
            EventKind::PointerRawUpdate => "pointerrawupdate",

            EventKind::MouseDown => "mousedown",
            EventKind::MouseUp => "mouseup",
            EventKind::MouseMove => "mousemove",
            EventKind::MouseEnter => "mouseenter",
            EventKind::MouseLeave => "mouseleave",
            EventKind::MouseOver => "mouseover",
            EventKind::MouseOut => "mouseout",
            EventKind::Click => "click",
            EventKind::AuxClick => "auxclick",
            EventKind::DblClick => "dblclick",
            EventKind::ContextMenu => "contextmenu",

            EventKind::Wheel => "wheel",

            EventKind::TouchStart => "touchstart",
            EventKind::TouchMove => "touchmove",
            EventKind::TouchEnd => "touchend",
            EventKind::TouchCancel => "touchcancel",

            EventKind::KeyDown => "keydown",
            EventKind::KeyUp => "keyup",

            EventKind::BeforeInput => "beforeinput",
            EventKind::Input => "input",
            EventKind::Change => "change",
            EventKind::CompositionStart => "compositionstart",
            EventKind::CompositionUpdate => "compositionupdate",
            EventKind::CompositionEnd => "compositionend",

            EventKind::Submit => "submit",
            EventKind::Reset => "reset",
            EventKind::Invalid => "invalid",
            EventKind::FormData => "formdata",

            EventKind::Focus => "focus",
            EventKind::Blur => "blur",
            EventKind::FocusIn => "focusin",
            EventKind::FocusOut => "focusout",

            EventKind::Select => "select",
            EventKind::SelectStart => "selectstart",
            EventKind::SelectionChange => "selectionchange",

            EventKind::Copy => "copy",
            EventKind::Cut => "cut",
            EventKind::Paste => "paste",

            EventKind::DragStart => "dragstart",
            EventKind::Drag => "drag",
            EventKind::DragEnd => "dragend",
            EventKind::DragEnter => "dragenter",
            EventKind::DragOver => "dragover",
            EventKind::DragLeave => "dragleave",
            EventKind::Drop => "drop",

            EventKind::Scroll => "scroll",
            EventKind::ScrollEnd => "scrollend",
            EventKind::ScrollSnapChange => "scrollsnapchange",
            EventKind::ScrollSnapChanging => "scrollsnapchanging",

            EventKind::AnimationStart => "animationstart",
            EventKind::AnimationEnd => "animationend",
            EventKind::AnimationIteration => "animationiteration",
            EventKind::AnimationCancel => "animationcancel",

            EventKind::TransitionStart => "transitionstart",
            EventKind::TransitionRun => "transitionrun",
            EventKind::TransitionEnd => "transitionend",
            EventKind::TransitionCancel => "transitioncancel",

            EventKind::Toggle => "toggle",
            EventKind::BeforeToggle => "beforetoggle",
            EventKind::Close => "close",
            EventKind::Cancel => "cancel",

            EventKind::Play => "play",
            EventKind::Pause => "pause",
            EventKind::Ended => "ended",
            EventKind::Playing => "playing",
            EventKind::Waiting => "waiting",
            EventKind::Stalled => "stalled",
            EventKind::Suspend => "suspend",
            EventKind::Seeking => "seeking",
            EventKind::Seeked => "seeked",
            EventKind::RateChange => "ratechange",
            EventKind::VolumeChange => "volumechange",
            EventKind::DurationChange => "durationchange",
            EventKind::TimeUpdate => "timeupdate",
            EventKind::LoadStart => "loadstart",
            EventKind::LoadedMetadata => "loadedmetadata",
            EventKind::LoadedData => "loadeddata",
            EventKind::CanPlay => "canplay",
            EventKind::CanPlayThrough => "canplaythrough",
            EventKind::Progress => "progress",
            EventKind::Emptied => "emptied",
            EventKind::MediaAbort => "abort",

            EventKind::Load => "load",
            EventKind::LoadEnd => "loadend",
            EventKind::Error => "error",
            EventKind::Abort => "abort",

            EventKind::Resize => "resize",
            EventKind::BeforeUnload => "beforeunload",
            EventKind::HashChange => "hashchange",
            EventKind::PopState => "popstate",
            EventKind::Online => "online",
            EventKind::Offline => "offline",
            EventKind::VisibilityChange => "visibilitychange",
            EventKind::PageShow => "pageshow",
            EventKind::PageHide => "pagehide",

            EventKind::SlotChange => "slotchange",

            EventKind::Mounted => "mounted",
            EventKind::Unmounted => "unmounted",

            EventKind::Custom(name) => name,
        }
    }
}

impl fmt::Display for EventKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
