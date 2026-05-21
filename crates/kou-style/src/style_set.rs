//! Pseudo-class / media-query overlays on top of a base [`Style`].
//!
//! A `StyleSet` carries the resting `base` style plus optional
//! overrides for interaction states (hover/focus/...) and
//! responsive contexts (media / container queries). Renderers pick
//! whichever overlay matches the current element state and merge it
//! over `base`.

use crate::style::Style;

#[derive(Clone, Debug, PartialEq)]
pub struct NthSelector {
    pub formula: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaQuery {
    pub query: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContainerQuery {
    pub query: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleSet {
    pub base: Style,
    pub hover: Option<Style>,
    pub focus: Option<Style>,
    pub focus_visible: Option<Style>,
    pub focus_within: Option<Style>,
    pub active: Option<Style>,
    pub disabled: Option<Style>,
    pub checked: Option<Style>,
    pub placeholder: Option<Style>,
    pub first_child: Option<Style>,
    pub last_child: Option<Style>,
    pub nth_child: Vec<(NthSelector, Style)>,
    pub media: Vec<(MediaQuery, Style)>,
    pub container: Vec<(ContainerQuery, Style)>,
}

impl StyleSet {
    pub fn new(base: Style) -> Self {
        Self {
            base,
            ..Default::default()
        }
    }

    pub fn hover(mut self, s: Style) -> Self {
        self.hover = Some(s);
        self
    }
    pub fn focus(mut self, s: Style) -> Self {
        self.focus = Some(s);
        self
    }
    pub fn focus_visible(mut self, s: Style) -> Self {
        self.focus_visible = Some(s);
        self
    }
    pub fn focus_within(mut self, s: Style) -> Self {
        self.focus_within = Some(s);
        self
    }
    pub fn active(mut self, s: Style) -> Self {
        self.active = Some(s);
        self
    }
    pub fn disabled(mut self, s: Style) -> Self {
        self.disabled = Some(s);
        self
    }
    pub fn checked(mut self, s: Style) -> Self {
        self.checked = Some(s);
        self
    }
    pub fn placeholder(mut self, s: Style) -> Self {
        self.placeholder = Some(s);
        self
    }
    pub fn first_child(mut self, s: Style) -> Self {
        self.first_child = Some(s);
        self
    }
    pub fn last_child(mut self, s: Style) -> Self {
        self.last_child = Some(s);
        self
    }
    pub fn nth_child(mut self, sel: NthSelector, s: Style) -> Self {
        self.nth_child.push((sel, s));
        self
    }
    pub fn media(mut self, q: MediaQuery, s: Style) -> Self {
        self.media.push((q, s));
        self
    }
    pub fn container(mut self, q: ContainerQuery, s: Style) -> Self {
        self.container.push((q, s));
        self
    }
}
