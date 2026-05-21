//! Synthetic click event — emitted after a matching `pointerdown`/`pointerup`
//! pair on the same target.

use crate::meta::EventMeta;
use crate::modifiers::Modifiers;
use crate::mouse::MouseButton;

/// Phase of a click — used to distinguish a normal click from a double-click,
/// triple-click, or an auxiliary-button click.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum ClickPhase {
    #[default]
    Single,
    Double,
    Triple,
    Auxiliary,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClickEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub button: MouseButton,
    pub modifiers: Modifiers,
    pub phase: ClickPhase,
    pub detail: u32,
    pub client_x: f32,
    pub client_y: f32,
}

impl<Id: Copy> ClickEvent<Id> {
    /// Minimal constructor matching the original 3-field API.
    pub fn new(target: Id, button: MouseButton, modifiers: Modifiers) -> Self {
        Self {
            target,
            current_target: target,
            meta: EventMeta::default(),
            button,
            modifiers,
            phase: ClickPhase::Single,
            detail: 1,
            client_x: 0.0,
            client_y: 0.0,
        }
    }
}
