//! Builder API for constructing host elements without a macro.
//!
//! This is the Phase-1 user surface; Phase 5 adds an `rsx!` macro that lowers
//! to these calls.

use kou_events::EventKind;
use kou_renderer::{AttrName, AttrValue, ElementTag};
use kou_style::Style;

use crate::element::{Element, EventHandler, HostElement};

/// Chainable builder for a host element.
pub struct ElementBuilder {
    inner: HostElement,
}

impl std::fmt::Debug for ElementBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ElementBuilder")
            .field("inner", &self.inner)
            .finish()
    }
}

impl ElementBuilder {
    pub fn new(tag: ElementTag) -> Self {
        Self {
            inner: HostElement {
                tag,
                style: Style::default(),
                attrs: Vec::new(),
                listeners: Vec::new(),
                children: Vec::new(),
                key: None,
            },
        }
    }

    pub fn style(mut self, style: Style) -> Self {
        self.inner.style = style;
        self
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.inner.key = Some(key.into());
        self
    }

    pub fn attr(mut self, name: AttrName, value: impl Into<AttrValue>) -> Self {
        self.inner.attrs.push((name, value.into()));
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.inner.children.push(child.into_element());
        self
    }

    pub fn children<I, E>(mut self, iter: I) -> Self
    where
        I: IntoIterator<Item = E>,
        E: IntoElement,
    {
        self.inner
            .children
            .extend(iter.into_iter().map(IntoElement::into_element));
        self
    }

    pub fn on(mut self, kind: EventKind, handler: EventHandler) -> Self {
        self.inner.listeners.push(EventHandler { kind, ..handler });
        self
    }

    pub fn on_click<F>(self, cb: F) -> Self
    where
        F: Fn(&kou_events::DomEvent<kou_renderer::HostId>) + 'static,
    {
        self.on(EventKind::Click, EventHandler::new(EventKind::Click, cb))
    }

    pub fn on_key_down<F>(self, cb: F) -> Self
    where
        F: Fn(&kou_events::DomEvent<kou_renderer::HostId>) + 'static,
    {
        self.on(
            EventKind::KeyDown,
            EventHandler::new(EventKind::KeyDown, cb),
        )
    }

    pub fn on_scroll<F>(self, cb: F) -> Self
    where
        F: Fn(&kou_events::DomEvent<kou_renderer::HostId>) + 'static,
    {
        self.on(EventKind::Scroll, EventHandler::new(EventKind::Scroll, cb))
    }

    pub fn build(self) -> Element {
        Element::Host(Box::new(self.inner))
    }
}

/// Anything convertible to an [`Element`] (so `child("text")` works).
pub trait IntoElement {
    fn into_element(self) -> Element;
}

impl IntoElement for Element {
    fn into_element(self) -> Element {
        self
    }
}

impl IntoElement for ElementBuilder {
    fn into_element(self) -> Element {
        self.build()
    }
}

impl IntoElement for &str {
    fn into_element(self) -> Element {
        Element::Text(self.to_owned())
    }
}

impl IntoElement for String {
    fn into_element(self) -> Element {
        Element::Text(self)
    }
}

pub fn div() -> ElementBuilder {
    ElementBuilder::new(ElementTag::Div)
}

pub fn span() -> ElementBuilder {
    ElementBuilder::new(ElementTag::Span)
}

pub fn button() -> ElementBuilder {
    ElementBuilder::new(ElementTag::Button)
}

pub fn input() -> ElementBuilder {
    ElementBuilder::new(ElementTag::Input)
}

pub fn text(s: impl Into<String>) -> Element {
    Element::Text(s.into())
}
