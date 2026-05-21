//! Renderer-agnostic conversion of native events to [`crate::DomEvent`].
//!
//! Each platform renderer (kou-tui, kou-web, kou-native) implements this
//! trait to translate its native event types into the universal
//! `DomEvent<Id>` form. All methods default to `None` so renderers only
//! implement what they actually emit.

use std::any::Any;

use crate::animation::AnimationEvent;
use crate::click::ClickEvent;
use crate::clipboard::ClipboardEvent;
use crate::composition::CompositionEvent;
use crate::drag::DragEvent;
use crate::focus::FocusEvent;
use crate::form::FormEvent;
use crate::input::InputEvent;
use crate::keyboard::KeyboardEvent;
use crate::media::MediaEvent;
use crate::mouse::MouseEvent;
use crate::pointer::PointerEvent;
use crate::toggle::ToggleEvent;
use crate::touch::TouchEvent;
use crate::transition::TransitionEvent;
use crate::wheel::WheelEvent;
use crate::window::WindowEvent;

pub trait EventConverter<Id: Copy + Eq + std::fmt::Debug + 'static> {
    fn convert_pointer(&self, _raw: &dyn Any, _target: Id) -> Option<PointerEvent<Id>> {
        None
    }
    fn convert_mouse(&self, _raw: &dyn Any, _target: Id) -> Option<MouseEvent<Id>> {
        None
    }
    fn convert_click(&self, _raw: &dyn Any, _target: Id) -> Option<ClickEvent<Id>> {
        None
    }
    fn convert_wheel(&self, _raw: &dyn Any, _target: Id) -> Option<WheelEvent<Id>> {
        None
    }
    fn convert_touch(&self, _raw: &dyn Any, _target: Id) -> Option<TouchEvent<Id>> {
        None
    }
    fn convert_keyboard(&self, _raw: &dyn Any, _target: Id) -> Option<KeyboardEvent<Id>> {
        None
    }
    fn convert_input(&self, _raw: &dyn Any, _target: Id) -> Option<InputEvent<Id>> {
        None
    }
    fn convert_focus(&self, _raw: &dyn Any, _target: Id) -> Option<FocusEvent<Id>> {
        None
    }
    fn convert_drag(&self, _raw: &dyn Any, _target: Id) -> Option<DragEvent<Id>> {
        None
    }
    fn convert_clipboard(&self, _raw: &dyn Any, _target: Id) -> Option<ClipboardEvent<Id>> {
        None
    }
    fn convert_composition(&self, _raw: &dyn Any, _target: Id) -> Option<CompositionEvent<Id>> {
        None
    }
    fn convert_form(&self, _raw: &dyn Any, _target: Id) -> Option<FormEvent<Id>> {
        None
    }
    fn convert_animation(&self, _raw: &dyn Any, _target: Id) -> Option<AnimationEvent<Id>> {
        None
    }
    fn convert_transition(&self, _raw: &dyn Any, _target: Id) -> Option<TransitionEvent<Id>> {
        None
    }
    fn convert_toggle(&self, _raw: &dyn Any, _target: Id) -> Option<ToggleEvent<Id>> {
        None
    }
    fn convert_media(&self, _raw: &dyn Any, _target: Id) -> Option<MediaEvent<Id>> {
        None
    }
    fn convert_window(&self, _raw: &dyn Any) -> Option<WindowEvent> {
        None
    }
}
