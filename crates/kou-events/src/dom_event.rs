//! The top-level [`DomEvent`] enum — what a renderer delivers to the
//! reconciler and what user-installed handlers receive.

use crate::animation::AnimationEvent;
use crate::animation::AnimationKind;
use crate::click::ClickEvent;
use crate::clipboard::ClipboardEvent;
use crate::clipboard::ClipboardKind;
use crate::composition::CompositionEvent;
use crate::composition::CompositionKind;
use crate::custom::CustomEvent;
use crate::drag::DragEvent;
use crate::drag::DragKind;
use crate::focus::FocusEvent;
use crate::focus::FocusKind;
use crate::form::FormEvent;
use crate::form::FormKind;
use crate::input::{BeforeInputEvent, ChangeEvent, InputEvent};
use crate::keyboard::{KeyKind, KeyboardEvent};
use crate::kind::EventKind;
use crate::media::{MediaEvent, MediaKind};
use crate::meta::EventMeta;
use crate::mounted::MountedEvent;
use crate::mouse::{MouseEvent, MouseKind};
use crate::pointer::{PointerEvent, PointerKind};
use crate::resource::{ResourceEvent, ResourceKind};
use crate::scroll::ScrollEvent;
use crate::selection::{SelectionEvent, SelectionKind};
use crate::toggle::{ToggleEvent, ToggleKind};
use crate::touch::{TouchEvent, TouchKind};
use crate::transition::TransitionEvent;
use crate::transition::TransitionKind;
use crate::wheel::WheelEvent;
use crate::window::WindowEvent;

/// A unified event delivered from a renderer into the core.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum DomEvent<Id> {
    Pointer(PointerEvent<Id>),
    Mouse(MouseEvent<Id>),
    Click(ClickEvent<Id>),
    Wheel(WheelEvent<Id>),
    Touch(TouchEvent<Id>),
    Keyboard(KeyboardEvent<Id>),
    Input(InputEvent<Id>),
    Change(ChangeEvent<Id>),
    BeforeInput(BeforeInputEvent<Id>),
    Composition(CompositionEvent<Id>),
    Form(FormEvent<Id>),
    Focus(FocusEvent<Id>),
    Selection(SelectionEvent<Id>),
    Clipboard(ClipboardEvent<Id>),
    Drag(DragEvent<Id>),
    Scroll(ScrollEvent<Id>),
    Animation(AnimationEvent<Id>),
    Transition(TransitionEvent<Id>),
    Toggle(ToggleEvent<Id>),
    Media(MediaEvent<Id>),
    Resource(ResourceEvent<Id>),
    /// Window-level events carry no host target.
    Window(WindowEvent),
    Mounted(MountedEvent<Id>),
    Custom(CustomEvent<Id>),
}

impl<Id: Copy + Eq + core::fmt::Debug + 'static> DomEvent<Id> {
    /// The node the event was originally dispatched at, or `None` for
    /// [`DomEvent::Window`] — window-level events carry no node target.
    pub fn try_target(&self) -> Option<Id> {
        match self {
            DomEvent::Window(_) => None,
            _ => Some(self.target()),
        }
    }

    /// The node the event was originally dispatched at.
    ///
    /// # Panics
    ///
    /// Panics on [`DomEvent::Window`] — use [`Self::try_target`] when the
    /// event may be window-level.
    pub fn target(&self) -> Id {
        match self {
            DomEvent::Pointer(e) => e.target,
            DomEvent::Mouse(e) => e.target,
            DomEvent::Click(e) => e.target,
            DomEvent::Wheel(e) => e.target,
            DomEvent::Touch(e) => e.target,
            DomEvent::Keyboard(e) => e.target,
            DomEvent::Input(e) => e.target,
            DomEvent::Change(e) => e.target,
            DomEvent::BeforeInput(e) => e.target,
            DomEvent::Composition(e) => e.target,
            DomEvent::Form(e) => e.target,
            DomEvent::Focus(e) => e.target,
            DomEvent::Selection(e) => e.target,
            DomEvent::Clipboard(e) => e.target,
            DomEvent::Drag(e) => e.target,
            DomEvent::Scroll(e) => e.target,
            DomEvent::Animation(e) => e.target,
            DomEvent::Transition(e) => e.target,
            DomEvent::Toggle(e) => e.target,
            DomEvent::Media(e) => e.target,
            DomEvent::Resource(e) => e.target,
            DomEvent::Window(_) => panic!("DomEvent::Window has no node target"),
            DomEvent::Mounted(e) => e.target,
            DomEvent::Custom(e) => e.target,
        }
    }

    /// The node whose listener is currently running, or `None` for
    /// [`DomEvent::Window`].
    pub fn try_current_target(&self) -> Option<Id> {
        match self {
            DomEvent::Window(_) => None,
            _ => Some(self.current_target()),
        }
    }

    /// The node whose listener is currently running.
    ///
    /// # Panics
    ///
    /// Panics on [`DomEvent::Window`] — use [`Self::try_current_target`]
    /// when the event may be window-level.
    pub fn current_target(&self) -> Id {
        match self {
            DomEvent::Pointer(e) => e.current_target,
            DomEvent::Mouse(e) => e.current_target,
            DomEvent::Click(e) => e.current_target,
            DomEvent::Wheel(e) => e.current_target,
            DomEvent::Touch(e) => e.current_target,
            DomEvent::Keyboard(e) => e.current_target,
            DomEvent::Input(e) => e.current_target,
            DomEvent::Change(e) => e.current_target,
            DomEvent::BeforeInput(e) => e.current_target,
            DomEvent::Composition(e) => e.current_target,
            DomEvent::Form(e) => e.current_target,
            DomEvent::Focus(e) => e.current_target,
            DomEvent::Selection(e) => e.current_target,
            DomEvent::Clipboard(e) => e.current_target,
            DomEvent::Drag(e) => e.current_target,
            DomEvent::Scroll(e) => e.current_target,
            DomEvent::Animation(e) => e.current_target,
            DomEvent::Transition(e) => e.current_target,
            DomEvent::Toggle(e) => e.current_target,
            DomEvent::Media(e) => e.current_target,
            DomEvent::Resource(e) => e.current_target,
            DomEvent::Window(_) => panic!("DomEvent::Window has no node target"),
            DomEvent::Mounted(e) => e.current_target,
            DomEvent::Custom(e) => e.current_target,
        }
    }

    /// Point [`Self::current_target`] at the node whose listeners are about
    /// to run. Called by the dispatcher before each node's listeners are
    /// invoked during capture/target/bubble walks. No-op for
    /// [`DomEvent::Window`].
    pub fn set_current_target(&mut self, id: Id) {
        match self {
            DomEvent::Pointer(e) => e.current_target = id,
            DomEvent::Mouse(e) => e.current_target = id,
            DomEvent::Click(e) => e.current_target = id,
            DomEvent::Wheel(e) => e.current_target = id,
            DomEvent::Touch(e) => e.current_target = id,
            DomEvent::Keyboard(e) => e.current_target = id,
            DomEvent::Input(e) => e.current_target = id,
            DomEvent::Change(e) => e.current_target = id,
            DomEvent::BeforeInput(e) => e.current_target = id,
            DomEvent::Composition(e) => e.current_target = id,
            DomEvent::Form(e) => e.current_target = id,
            DomEvent::Focus(e) => e.current_target = id,
            DomEvent::Selection(e) => e.current_target = id,
            DomEvent::Clipboard(e) => e.current_target = id,
            DomEvent::Drag(e) => e.current_target = id,
            DomEvent::Scroll(e) => e.current_target = id,
            DomEvent::Animation(e) => e.current_target = id,
            DomEvent::Transition(e) => e.current_target = id,
            DomEvent::Toggle(e) => e.current_target = id,
            DomEvent::Media(e) => e.current_target = id,
            DomEvent::Resource(e) => e.current_target = id,
            DomEvent::Window(_) => {}
            DomEvent::Mounted(e) => e.current_target = id,
            DomEvent::Custom(e) => e.current_target = id,
        }
    }

    /// Whether this event participates in the bubble phase, derived from the
    /// event kind (DOM semantics). `pointerenter`/`pointerleave`,
    /// `mouseenter`/`mouseleave` and `focus`/`blur` are delivered to the
    /// target only; everything else bubbles. (`focusin`/`focusout` are the
    /// bubbling counterparts of `focus`/`blur`.)
    pub fn bubbles(&self) -> bool {
        match self {
            DomEvent::Pointer(e) => !matches!(e.kind, PointerKind::Enter | PointerKind::Leave),
            DomEvent::Mouse(e) => !matches!(e.kind, MouseKind::Enter | MouseKind::Leave),
            DomEvent::Focus(e) => !matches!(e.kind, FocusKind::Focus | FocusKind::Blur),
            _ => true,
        }
    }

    pub fn meta(&self) -> &EventMeta {
        match self {
            DomEvent::Pointer(e) => &e.meta,
            DomEvent::Mouse(e) => &e.meta,
            DomEvent::Click(e) => &e.meta,
            DomEvent::Wheel(e) => &e.meta,
            DomEvent::Touch(e) => &e.meta,
            DomEvent::Keyboard(e) => &e.meta,
            DomEvent::Input(e) => &e.meta,
            DomEvent::Change(e) => &e.meta,
            DomEvent::BeforeInput(e) => &e.meta,
            DomEvent::Composition(e) => &e.meta,
            DomEvent::Form(e) => &e.meta,
            DomEvent::Focus(e) => &e.meta,
            DomEvent::Selection(e) => &e.meta,
            DomEvent::Clipboard(e) => &e.meta,
            DomEvent::Drag(e) => &e.meta,
            DomEvent::Scroll(e) => &e.meta,
            DomEvent::Animation(e) => &e.meta,
            DomEvent::Transition(e) => &e.meta,
            DomEvent::Toggle(e) => &e.meta,
            DomEvent::Media(e) => &e.meta,
            DomEvent::Resource(e) => &e.meta,
            DomEvent::Window(e) => &e.meta,
            DomEvent::Mounted(e) => &e.meta,
            DomEvent::Custom(e) => &e.meta,
        }
    }

    /// Mark the default action as prevented (sets a `Cell` flag in the
    /// event's metadata).
    pub fn prevent_default(&self) {
        self.meta().default_prevented.set(true);
    }

    /// Stop the event from bubbling further up the tree.
    pub fn stop_propagation(&self) {
        self.meta().propagation_stopped.set(true);
    }

    /// Stop the event from reaching any further listeners — the remaining
    /// listeners on the current target *and* everything up the tree.
    pub fn stop_immediate_propagation(&self) {
        let meta = self.meta();
        meta.propagation_stopped.set(true);
        meta.immediate_stopped.set(true);
    }

    pub fn kind(&self) -> EventKind {
        match self {
            DomEvent::Pointer(e) => match e.kind {
                PointerKind::Down => EventKind::PointerDown,
                PointerKind::Up => EventKind::PointerUp,
                PointerKind::Move => EventKind::PointerMove,
                PointerKind::Enter => EventKind::PointerEnter,
                PointerKind::Leave => EventKind::PointerLeave,
                PointerKind::Over => EventKind::PointerOver,
                PointerKind::Out => EventKind::PointerOut,
                PointerKind::Cancel => EventKind::PointerCancel,
                PointerKind::GotCapture => EventKind::GotPointerCapture,
                PointerKind::LostCapture => EventKind::LostPointerCapture,
                PointerKind::RawUpdate => EventKind::PointerRawUpdate,
            },
            DomEvent::Mouse(e) => match e.kind {
                MouseKind::Down => EventKind::MouseDown,
                MouseKind::Up => EventKind::MouseUp,
                MouseKind::Move => EventKind::MouseMove,
                MouseKind::Enter => EventKind::MouseEnter,
                MouseKind::Leave => EventKind::MouseLeave,
                MouseKind::Over => EventKind::MouseOver,
                MouseKind::Out => EventKind::MouseOut,
                MouseKind::ContextMenu => EventKind::ContextMenu,
                MouseKind::AuxClick => EventKind::AuxClick,
                MouseKind::DblClick => EventKind::DblClick,
            },
            DomEvent::Click(_) => EventKind::Click,
            DomEvent::Wheel(_) => EventKind::Wheel,
            DomEvent::Touch(e) => match e.kind {
                TouchKind::Start => EventKind::TouchStart,
                TouchKind::Move => EventKind::TouchMove,
                TouchKind::End => EventKind::TouchEnd,
                TouchKind::Cancel => EventKind::TouchCancel,
            },
            DomEvent::Keyboard(e) => match e.kind {
                KeyKind::Down => EventKind::KeyDown,
                KeyKind::Up => EventKind::KeyUp,
            },
            DomEvent::Input(_) => EventKind::Input,
            DomEvent::Change(_) => EventKind::Change,
            DomEvent::BeforeInput(_) => EventKind::BeforeInput,
            DomEvent::Composition(e) => match e.kind {
                CompositionKind::Start => EventKind::CompositionStart,
                CompositionKind::Update => EventKind::CompositionUpdate,
                CompositionKind::End => EventKind::CompositionEnd,
            },
            DomEvent::Form(e) => match e.kind {
                FormKind::Submit => EventKind::Submit,
                FormKind::Reset => EventKind::Reset,
                FormKind::Invalid => EventKind::Invalid,
                FormKind::FormData => EventKind::FormData,
            },
            DomEvent::Focus(e) => match e.kind {
                FocusKind::Focus => EventKind::Focus,
                FocusKind::Blur => EventKind::Blur,
                FocusKind::FocusIn => EventKind::FocusIn,
                FocusKind::FocusOut => EventKind::FocusOut,
            },
            DomEvent::Selection(e) => match e.kind {
                SelectionKind::Select => EventKind::Select,
                SelectionKind::SelectStart => EventKind::SelectStart,
                SelectionKind::SelectionChange => EventKind::SelectionChange,
            },
            DomEvent::Clipboard(e) => match e.kind {
                ClipboardKind::Copy => EventKind::Copy,
                ClipboardKind::Cut => EventKind::Cut,
                ClipboardKind::Paste => EventKind::Paste,
            },
            DomEvent::Drag(e) => match e.kind {
                DragKind::Start => EventKind::DragStart,
                DragKind::Drag => EventKind::Drag,
                DragKind::End => EventKind::DragEnd,
                DragKind::Enter => EventKind::DragEnter,
                DragKind::Over => EventKind::DragOver,
                DragKind::Leave => EventKind::DragLeave,
                DragKind::Drop => EventKind::Drop,
            },
            DomEvent::Scroll(_) => EventKind::Scroll,
            DomEvent::Animation(e) => match e.kind {
                AnimationKind::Start => EventKind::AnimationStart,
                AnimationKind::End => EventKind::AnimationEnd,
                AnimationKind::Iteration => EventKind::AnimationIteration,
                AnimationKind::Cancel => EventKind::AnimationCancel,
            },
            DomEvent::Transition(e) => match e.kind {
                TransitionKind::Start => EventKind::TransitionStart,
                TransitionKind::Run => EventKind::TransitionRun,
                TransitionKind::End => EventKind::TransitionEnd,
                TransitionKind::Cancel => EventKind::TransitionCancel,
            },
            DomEvent::Toggle(e) => match e.kind {
                ToggleKind::Toggle => EventKind::Toggle,
                ToggleKind::BeforeToggle => EventKind::BeforeToggle,
                ToggleKind::Close => EventKind::Close,
                ToggleKind::Cancel => EventKind::Cancel,
            },
            DomEvent::Media(e) => match e.kind {
                MediaKind::Play => EventKind::Play,
                MediaKind::Pause => EventKind::Pause,
                MediaKind::Ended => EventKind::Ended,
                MediaKind::Playing => EventKind::Playing,
                MediaKind::Waiting => EventKind::Waiting,
                MediaKind::Stalled => EventKind::Stalled,
                MediaKind::Suspend => EventKind::Suspend,
                MediaKind::Seeking => EventKind::Seeking,
                MediaKind::Seeked => EventKind::Seeked,
                MediaKind::RateChange => EventKind::RateChange,
                MediaKind::VolumeChange => EventKind::VolumeChange,
                MediaKind::DurationChange => EventKind::DurationChange,
                MediaKind::TimeUpdate => EventKind::TimeUpdate,
                MediaKind::LoadStart => EventKind::LoadStart,
                MediaKind::LoadedMetadata => EventKind::LoadedMetadata,
                MediaKind::LoadedData => EventKind::LoadedData,
                MediaKind::CanPlay => EventKind::CanPlay,
                MediaKind::CanPlayThrough => EventKind::CanPlayThrough,
                MediaKind::Progress => EventKind::Progress,
                MediaKind::Emptied => EventKind::Emptied,
                MediaKind::Abort => EventKind::MediaAbort,
            },
            DomEvent::Resource(e) => match e.kind {
                ResourceKind::Load => EventKind::Load,
                ResourceKind::LoadEnd => EventKind::LoadEnd,
                ResourceKind::Error => EventKind::Error,
                ResourceKind::Abort => EventKind::Abort,
            },
            DomEvent::Window(e) => match e.kind {
                crate::window::WindowKind::Resize => EventKind::Resize,
                crate::window::WindowKind::BeforeUnload => EventKind::BeforeUnload,
                crate::window::WindowKind::HashChange => EventKind::HashChange,
                crate::window::WindowKind::PopState => EventKind::PopState,
                crate::window::WindowKind::Online => EventKind::Online,
                crate::window::WindowKind::Offline => EventKind::Offline,
                crate::window::WindowKind::VisibilityChange => EventKind::VisibilityChange,
                crate::window::WindowKind::PageShow => EventKind::PageShow,
                crate::window::WindowKind::PageHide => EventKind::PageHide,
            },
            DomEvent::Mounted(_) => EventKind::Mounted,
            DomEvent::Custom(_) => EventKind::Custom("custom"),
        }
    }
}
