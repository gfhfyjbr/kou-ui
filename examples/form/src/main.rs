//! Phase-1.5 smoke test: controlled inputs, checkbox, submit, ARIA.
//!
//! Two text fields and one checkbox feed a model held in `use_state` /
//! `use_controlled_input`. The Submit button reads the model and renders
//! the latest snapshot below itself. Enter inside any field also submits.

use kou::events::{DomEvent, EventKind, Key};
use kou::hooks::use_controlled_input;
use kou::prelude::*;
use kou::style::{AlignItems, BorderStyle, Dimension, JustifyContent};

const APP_BG: Color = Color::rgb(20, 20, 30);
const FIELD_BG: Color = Color::rgb(40, 40, 55);
const FIELD_BORDER: Color = Color::rgb(70, 75, 95);
const SUBMIT_BG: Color = Color::rgb(60, 140, 80);
const CHECKBOX_BG: Color = Color::rgb(60, 95, 145);

// Submit button bevel — mirrors Textual's `Button.-success`:
//   border-top:    tall $success-lighten-2  (raised highlight)
//   border-bottom: tall $success-darken-3   (dropped shadow)
// Same SUBMIT_BG fill in the middle; the two edge tones fake the 3-D
// "raised key" affordance that telegraphs "clickable".
const SUBMIT_BORDER_TOP: Color = Color::rgb(110, 200, 135);
const SUBMIT_BORDER_BOTTOM: Color = Color::rgb(30, 80, 45);

// Same bevel formula applied to the checkbox swatch — lighter top edge,
// darker bottom edge of the CHECKBOX_BG base.
const CHECKBOX_BORDER_TOP: Color = Color::rgb(110, 150, 200);
const CHECKBOX_BORDER_BOTTOM: Color = Color::rgb(25, 55, 95);

fn form_app() -> Element {
    let (name, on_name_input) = use_controlled_input("");
    let (email, on_email_input) = use_controlled_input("");
    let (subscribed, set_subscribed) = use_state(|| false);
    let (submitted_msg, set_submitted_msg) = use_state(String::new);

    let on_submit = {
        let name = name.clone();
        let email = email.clone();
        let subscribed = subscribed.clone();
        let set_submitted_msg = set_submitted_msg.clone();
        move |_event: &DomEvent<_>| {
            set_submitted_msg.set(format!(
                "Submitted: name={}, email={}, subscribed={}",
                *name, *email, *subscribed,
            ));
        }
    };

    let on_toggle_sub = {
        let set_subscribed = set_subscribed.clone();
        move |_event: &DomEvent<_>| {
            set_subscribed.update(|value| *value = !*value);
        }
    };

    let on_field_keys = {
        let on_submit = on_submit.clone();
        move |event: &DomEvent<_>| {
            if let DomEvent::Keyboard(key_event) = event
                && matches!(key_event.key, Key::Enter)
            {
                on_submit(event);
            }
        }
    };

    // Border style varies between fields to demo Textual's flavour
    // catalogue. The structure is identical — only `border_style`
    // changes — so users can pick the visual that fits the layout.
    //
    // `min_height(3)` is the *outer* height: form widgets use a
    // border-box budget (kou's user-agent default for `Input` /
    // `TextArea`), so the 3 rows decompose into 1 border + 1 content
    // + 1 border — same as Textual's `Input { height: 3 }`. The
    // border sits flush against the inner fill, no spare row of
    // background bleeds between text and rim.
    let field_style = |style: BorderStyle| {
        Style::flex_row()
            .min_height(Dimension::Length(3.0))
            .padding_x(2)
            .padding_y(2)
            .padding_bottom(3)
            .align_content(kou::style::AlignContent::Center)
            .background(FIELD_BG)
            .color(Color::WHITE)
            // .border(1.0)
            .border_style(style)
            .justify_content(JustifyContent::Center)
            // .align_self(kou::style::AlignSelf::Center)
            .border_color(FIELD_BORDER)
    };

    div()
        .style(
            Style::flex_col()
                .padding(2)
                .gap(2.0)
                .background(APP_BG)
                .color(Color::WHITE),
        )
        .role(Role::Form)
        .aria_label("Registration form")
        .child(
            div().style(Style::flex_col()).child(text("Name:")).child(
                input()
                    .text()
                    .placeholder("Your name")
                    .value((*name).clone())
                    .on(EventKind::Input, on_name_input)
                    .on_key_down(on_field_keys.clone())
                    .aria_label("Name")
                    .aria_required(true)
                    .style(field_style(BorderStyle::Tab)),
            ),
        )
        .child(
            div().style(Style::flex_col()).child(text("Email:")).child(
                input()
                    .email()
                    .placeholder("[email protected]")
                    .value((*email).clone())
                    .on(EventKind::Input, on_email_input)
                    .on_key_down(on_field_keys.clone())
                    .aria_label("Email")
                    .aria_required(true)
                    .style(field_style(BorderStyle::Tab)),
            ),
        )
        .child(
            div()
                .style(Style::flex_row().gap(1.0).align_items(AlignItems::Center))
                .child(
                    div()
                        .style(
                            Style::flex_row()
                                // .padding(1.0)
                                .background(CHECKBOX_BG)
                                .color(Color::WHITE)
                                .border_width(1)
                                .border_style(BorderStyle::Hkey)
                                .border_top_color(CHECKBOX_BORDER_TOP)
                                .border_bottom_color(CHECKBOX_BORDER_BOTTOM)
                                .align_items(AlignItems::Center)
                                .justify_content(JustifyContent::Center),
                        )
                        .on_click(on_toggle_sub)
                        .child(text(if *subscribed { "[x]" } else { "[ ]" })),
                )
                .child(text(" Subscribe to newsletter")),
        )
        .child(
            button()
                .style(
                    Style::flex_row()
                        // .height(2.0)
                        // .padding_bottom(1)
                        .background(SUBMIT_BG)
                        .border_width(1)
                        .border_style(BorderStyle::Hkey)
                        // Bevel: highlight on top, shadow at the bottom.
                        // The horizontal-keyline (`Hkey`) glyphs `▔` / `▁`
                        // each take their own colour — mimics Textual's
                        // `border-top: tall lighten` / `border-bottom: tall darken`.
                        .border_top_color(SUBMIT_BORDER_TOP)
                        .border_bottom_color(SUBMIT_BORDER_BOTTOM)
                        .color(Color::WHITE)
                        .justify_content(JustifyContent::Center)
                        .align_items(AlignItems::Center),
                )
                .on_click(on_submit)
                .aria_label("Submit form")
                .child(text("Submit")),
        )
        .child(text((*submitted_msg).clone()))
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou::tui::launch(form_app)?;
    Ok(())
}
