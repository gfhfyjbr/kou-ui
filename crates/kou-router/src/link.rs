//! Navigation primitives — [`link`] and [`nav_link`].
//!
//! Neither is wrapped in [`kou_core::component`]: each is a plain function
//! returning an `Element` that the caller drops into its own tree. That's
//! fine because [`use_context`](kou_hooks::use_context) doesn't take a hook
//! slot — calling it inside a helper just adds a subscription to the parent
//! scope. The visible win: links accept arbitrary captured data (href,
//! computed styles, …) without forcing the user to wrap them in a typed
//! component.

use kou_core::{Element, ElementBuilder, IntoElement, a};
use kou_hooks::use_context;
use kou_renderer::AttrName;
use kou_style::Style;

use crate::context::RouterContext;

/// Anchor-style link that pushes a new history entry on click.
///
/// ```ignore
/// link("/about", text("About"))
/// link_styled("/users/42", text("Profile"), Style::flex_row().color(...))
/// ```
///
/// The generated `<a>` carries an `href` attribute so accessibility tools
/// pick it up; on web that's also what `Cmd-click` / "open in new tab" uses.
/// Click is intercepted with `prevent_default`-style routing: we call
/// `navigate(href)` ourselves.
pub fn link(href: impl Into<String>, child: impl IntoElement) -> Element {
    link_builder(href, child).build()
}

/// Convenience: same as [`link`] but applies a [`Style`].
pub fn link_styled(href: impl Into<String>, child: impl IntoElement, style: Style) -> Element {
    link_builder(href, child).style(style).build()
}

/// Lower-level constructor — returns the `<a>` builder unevaluated so the
/// caller can attach extra attributes / event handlers before `.build()`.
pub fn link_builder(href: impl Into<String>, child: impl IntoElement) -> ElementBuilder<kou_core::AElementType> {
    let href = href.into();
    let ctx = use_context::<RouterContext>();
    let navigate = ctx.as_ref().map(|c| c.navigate.clone());
    let href_for_click = href.clone();
    a()
        .attr(AttrName::Href, href.clone())
        .on_click(move |_| {
            if let Some(nav) = navigate.as_ref() {
                nav(&href_for_click);
            }
        })
        .child(child)
}

/// Active-aware link: receives a style for the "currently on this path"
/// case and another for the inactive case.
///
/// "Active" is determined by an exact match between the link's `href` and
/// the current router path. For prefix matching, write the comparison
/// yourself with `use_route().path`.
pub fn nav_link(
    href: impl Into<String>,
    child: impl IntoElement,
    active_style: Style,
    inactive_style: Style,
) -> Element {
    let href = href.into();
    let ctx = use_context::<RouterContext>();
    let active = ctx
        .as_ref()
        .map(|c| c.path == href)
        .unwrap_or(false);
    let style = if active { active_style } else { inactive_style };

    let navigate = ctx.as_ref().map(|c| c.navigate.clone());
    let href_for_click = href.clone();
    let mut builder = a()
        .style(style)
        .attr(AttrName::Href, href.clone())
        .on_click(move |_| {
            if let Some(nav) = navigate.as_ref() {
                nav(&href_for_click);
            }
        });
    if active {
        builder = builder.aria("current", "page");
    }
    builder.child(child).build()
}


