//! Phase-1.5 smoke test: controlled inputs, checkbox, submit, ARIA.
//!
//! Two text fields and one checkbox feed a model held in `use_state` /
//! `use_controlled_input`. The Submit button reads the model and renders
//! the latest snapshot below itself. Enter inside any field also submits.
//!
//! The form deliberately uses bare `input()`, `input().checkbox()` and
//! `button()` calls — every visual (the bevelled submit key, the blue
//! checkbox swatch, the framed text inputs) comes from the user-agent
//! default styles baked into the builder. Holding the mouse button down
//! on the submit / checkbox darkens the fill and flips the top/bottom
//! bevel so the rim looks recessed; releasing restores the raised look.

use kou::events::{DomEvent, EventKind, Key};
use kou::hooks::use_controlled_input;
use kou::prelude::*;
use kou::style::AlignItems;

const APP_BG: Color = Color::rgb(20, 20, 30);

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
            div()
                .style(Style::flex_col())
                .child(text("Name:"))
                .child(
                    input()
                        .text()
                        .placeholder("Your name")
                        .value((*name).clone())
                        .on(EventKind::Input, on_name_input)
                        .on_key_down(on_field_keys.clone())
                        .aria_label("Name")
                        .aria_required(true),
                ),
        )
        .child(
            div()
                .style(Style::flex_col())
                .child(text("Email:"))
                .child(
                    input()
                        .email()
                        .placeholder("[email protected]")
                        .value((*email).clone())
                        .on(EventKind::Input, on_email_input)
                        .on_key_down(on_field_keys.clone())
                        .aria_label("Email")
                        .aria_required(true),
                ),
        )
        .child(
            div()
                .style(Style::flex_row().gap(1.0).align_items(AlignItems::Center))
                .child(
                    input()
                        .checkbox()
                        .checked(*subscribed)
                        .on_click(on_toggle_sub)
                        .aria_label("Subscribe"),
                )
                .child(text(" Subscribe to newsletter")),
        )
        .child(
            button()
                .on_click(on_submit)
                .aria_label("Submit form")
                .child(text("Submit")),
        )
        .child(if submitted_msg.is_empty() {
            None
        } else {
            Some(text((*submitted_msg).clone()))
        })
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou::tui::launch(form_app)?;
    Ok(())
}
