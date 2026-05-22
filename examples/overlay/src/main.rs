//! Absolute-positioning smoke test: toast + modal overlay.
//!
//! Two trigger buttons sit in the main page. One pops a small toast
//! pinned to the top-right of the viewport via `position: fixed`. The
//! other opens a fixed-size modal dialog parked by explicit `top` /
//! `left` offsets. Both layers use `z-index` to stack above the page.
//!
//! Demonstrates three pieces of the layout system working together:
//!   * `Style::fixed()` / `Style::absolute()` — taking a node out of
//!     the in-flow column.
//!   * `.top()` / `.right()` / `.left()` — anchoring it to viewport
//!     edges (or to the nearest non-static ancestor).
//!   * `.z_index(n)` — painting above siblings, with the modal on
//!     top of the toast on top of the page.

use kou::events::DomEvent;
use kou::prelude::*;
use kou::style::{AlignItems, AlignSelf, Dimension, JustifyContent};

const PAGE_BG: Color = Color::rgb(20, 20, 30);
const SURFACE: Color = Color::rgb(40, 40, 60);
const SURFACE_BORDER: Color = Color::rgb(120, 120, 160);
const TOAST_BG: Color = Color::rgb(60, 140, 80);

fn overlay_app() -> Element {
    let (toast_open, set_toast_open) = use_state(|| false);
    let (modal_open, set_modal_open) = use_state(|| false);

    let toggle_toast = {
        let set_toast_open = set_toast_open.clone();
        move |_event: &DomEvent<_>| {
            set_toast_open.update(|open| *open = !*open);
        }
    };

    let open_modal = {
        let set_modal_open = set_modal_open.clone();
        move |_event: &DomEvent<_>| set_modal_open.set(true)
    };

    let close_modal = {
        let set_modal_open = set_modal_open.clone();
        move |_event: &DomEvent<_>| set_modal_open.set(false)
    };

    div()
        .style(
            Style::flex_col()
                // Marking the root `relative` is what lets `absolute`
                // descendants anchor to *this* div instead of the
                // viewport. `fixed` ignores this and goes straight to
                // the viewport — that's how the toast clips to the
                // corner regardless of where in the tree it sits.
                //
                // The kou-tui framework root is itself a centred flex
                // column, so a naive page <div> would shrink to fit
                // its longest line and float in the middle of the
                // terminal. Two overrides keep the page edge-to-edge:
                //   * `align_self: Stretch` — fills the cross axis
                //     (horizontal in flex_col), beating the parent's
                //     `align_items: Center`.
                //   * `flex_grow: 1` — claims all remaining main-axis
                //     space (vertical), beating the parent's
                //     `justify_content: Center` distribution.
                .relative()
                .align_self(AlignSelf::Stretch)
                .flex_grow(1.0)
                .padding(2)
                .gap(1.0)
                .align_items(AlignItems::Start)
                .background(PAGE_BG)
                .color(Color::WHITE),
        )
        .child(text("Overlay demo"))
        .child(text("Click a button to pop the layer."))
        .child(
            div()
                .style(Style::flex_row().gap(2.0))
                .child(button().on_click(toggle_toast).child(text("Toggle toast")))
                .child(button().on_click(open_modal).child(text("Open modal"))),
        )
        .child(text("(page text under any overlay stays clickable)"))
        // ── Toast layer ─────────────────────────────────────────
        // `fixed` + `top(1) right(2)` pins the box one row below
        // and two cells in from the viewport's top-right corner,
        // independent of the page's padding / flex-flow. A high
        // `z_index` keeps it above the page but below the modal.
        .child(if *toast_open {
            Some(
                div()
                    .style(
                        Style::flex_row()
                            .fixed()
                            .top(1)
                            .right(2)
                            .padding_x(2)
                            .padding_y(0)
                            .background(TOAST_BG)
                            .color(Color::WHITE)
                            .z_index(50),
                    )
                    .child(text("[toast] Saved!"))
                    .into_element(),
            )
        } else {
            None
        })
        // ── Modal layer ─────────────────────────────────────────
        // Full-viewport backdrop (`fixed` + inset 0) dims the page,
        // and a centred dialog floats above it. Clicking the
        // backdrop dismisses; clicks inside the dialog stop on the
        // dialog's own handlers without bubbling.
        .child(if *modal_open {
            Some(
                div()
                    .style(
                        Style::flex_col()
                            .fixed()
                            .top(0)
                            .right(0)
                            .bottom(0)
                            .left(0)
                            .background(Color::rgba(0, 0, 0, 160))
                            .justify_content(JustifyContent::Center)
                            .align_items(AlignItems::Center)
                            .z_index(100),
                    )
                    .on_click(close_modal.clone())
                    .child(
                        div()
                            .style(
                                Style::flex_col()
                                    .width(Dimension::Length(40.0))
                                    .padding(2)
                                    .gap(1.0)
                                    .background(SURFACE)
                                    .color(Color::WHITE)
                                    .border_width(1)
                                    .border_color(SURFACE_BORDER)
                                    .justify_content(JustifyContent::Center)
                                    .align_items(AlignItems::Center),
                            )
                            .child(text("== Modal =="))
                            .child(text("Click Close or the backdrop."))
                            .child(button().on_click(close_modal).child(text("Close"))),
                    )
                    .into_element(),
            )
        } else {
            None
        })
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou::tui::launch(overlay_app)?;
    Ok(())
}
