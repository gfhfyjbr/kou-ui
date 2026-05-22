//! Routing smoke test.
//!
//! Three pages — home, about, and a parametrised profile — share a common
//! `shell()` that draws the header, nav bar, footer and installs a global
//! keyboard handler. Crucially the shell lives **inside** the `Router`:
//! `use_navigate` / `use_back` only see a `RouterContext` once `provide`
//! up in the router root has run, so calling them above the router would
//! panic. The shell sits below — every page renders through it, so the
//! hooks find the context every time.
//!
//! Keys (mind the focus must be in the terminal):
//!
//! * `h`        → `/`
//! * `a`        → `/about`
//! * `1` / `2`  → `/users/1` / `/users/2`
//! * `b`        → back
//! * `f`        → forward
//! * `r`        → replace current entry with `/` (won't grow history)
//! * `Esc`      → quit (the TUI renderer owns this)

use kou::events::{DomEvent, Key};
use kou::prelude::*;
use kou::router::{
    Router, link_styled, routes, use_back, use_can_back, use_can_forward, use_forward,
    use_navigate, use_params, use_replace, use_route,
};
use kou::style::{AlignItems, Dimension, JustifyContent};

const APP_BG: Color = Color::rgb(20, 20, 30);
const HEADER_BG: Color = Color::rgb(45, 25, 65);
const NAV_BG: Color = Color::rgb(30, 30, 45);
const FOOTER_BG: Color = Color::rgb(25, 25, 40);
const LINK_BG: Color = Color::rgb(60, 95, 145);
const LINK_BG_ACTIVE: Color = Color::rgb(120, 80, 180);
const LINK_BG_DISABLED: Color = Color::rgb(50, 55, 70);

fn nav_button_style(active: bool) -> Style {
    Style::flex_row()
        .padding_x(2)
        .padding_y(1)
        .background(if active { LINK_BG_ACTIVE } else { LINK_BG })
        .color(Color::WHITE)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
}

fn ghost_button_style(enabled: bool) -> Style {
    Style::flex_row()
        .padding_x(2)
        .padding_y(1)
        .background(if enabled { LINK_BG } else { LINK_BG_DISABLED })
        .color(if enabled {
            Color::WHITE
        } else {
            Color::rgb(120, 120, 140)
        })
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
}

fn header() -> Element {
    let path = use_route();
    div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding(1.0)
                .gap(2.0)
                .background(HEADER_BG)
                .color(Color::WHITE)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::FlexStart),
        )
        .child(div().child(text("kou-router demo")))
        .child(
            div()
                .style(
                    Style::flex_row()
                        .flex_grow(1.0)
                        .color(Color::rgb(180, 180, 200)),
                )
                .child(text(format!(" path: {path}"))),
        )
        .build()
}

fn nav_bar() -> Element {
    let path = use_route();
    let is_active = |p: &str| {
        if p == "/" {
            path == "/"
        } else {
            path == p || path.starts_with(&format!("{p}/"))
        }
    };

    // The back / forward "buttons" use the same anchor element but call
    // the imperative history primitives instead of routing somewhere.
    let back = use_back();
    let forward = use_forward();
    let can_back = use_can_back();
    let can_forward = use_can_forward();

    let on_back_click = move |_event: &DomEvent<_>| {
        back();
    };
    let on_forward_click = move |_event: &DomEvent<_>| {
        forward();
    };

    div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding(1.0)
                .gap(1.0)
                .background(NAV_BG),
        )
        .child(
            div()
                .style(ghost_button_style(can_back))
                .on_click(on_back_click)
                .child(text(" < back ")),
        )
        .child(
            div()
                .style(ghost_button_style(can_forward))
                .on_click(on_forward_click)
                .child(text(" forward > ")),
        )
        .child(link_styled(
            "/",
            text(" Home "),
            nav_button_style(is_active("/")),
        ))
        .child(link_styled(
            "/about",
            text(" About "),
            nav_button_style(is_active("/about")),
        ))
        .child(link_styled(
            "/users/1",
            text(" User 1 "),
            nav_button_style(is_active("/users/1")),
        ))
        .child(link_styled(
            "/users/2",
            text(" User 2 "),
            nav_button_style(is_active("/users/2")),
        ))
        .build()
}

fn footer() -> Element {
    div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding(1.0)
                .background(FOOTER_BG)
                .color(Color::rgb(190, 190, 210)),
        )
        .child(text(
            " h home | a about | 1/2 user | b back | f forward | r replace | Esc quit ",
        ))
        .build()
}

/// Wraps page-specific content in the standard chrome: header, nav bar,
/// keyboard handler, footer.
///
/// Lives **inside** the [`Router`] (each page calls `shell(...)` to wrap its
/// own content) — that's how the hooks (`use_navigate`, `use_back`, …) see
/// the router's context.
fn shell(content: Element) -> Element {
    let navigate = use_navigate();
    let back = use_back();
    let forward = use_forward();
    let replace = use_replace();

    let on_key = move |event: &DomEvent<_>| {
        let DomEvent::Keyboard(ke) = event else {
            return;
        };
        match ke.key {
            Key::Char('h') => navigate("/"),
            Key::Char('a') => navigate("/about"),
            Key::Char('1') => navigate("/users/1"),
            Key::Char('2') => navigate("/users/2"),
            Key::Char('b') => {
                back();
            }
            Key::Char('f') => {
                forward();
            }
            Key::Char('r') => replace("/"),
            _ => {}
        }
    };

    div()
        .style(
            Style::flex_col()
                .width(Dimension::Percent(100.0))
                .height(Dimension::Percent(100.0))
                .background(APP_BG)
                .color(Color::WHITE),
        )
        .on_key_down(on_key)
        .child(header())
        .child(nav_bar())
        .child(
            div()
                .style(
                    Style::flex_col()
                        .width(Dimension::Percent(100.0))
                        .flex_grow(1.0)
                        .min_height(Dimension::Length(0.0))
                        .padding(2.0)
                        .gap(1.0)
                        .background(APP_BG)
                        .color(Color::WHITE),
                )
                .child(content),
        )
        .child(footer())
        .build()
}

// ── pages ──────────────────────────────────────────────────────────────────

fn home_page() -> Element {
    shell(
        div()
            .style(Style::flex_col().gap(1.0))
            .child(text("Welcome home, друг!"))
            .child(text(""))
            .child(text("Click any nav button or use the keyboard:"))
            .child(text("  h — home    a — about    1/2 — profile"))
            .child(text("  b — back    f — forward  r — replace with /"))
            .build(),
    )
}

fn about_page() -> Element {
    shell(
        div()
            .style(Style::flex_col().gap(1.0))
            .child(text("About"))
            .child(text(""))
            .child(text(
                "This page is rendered when the path matches /about.",
            ))
            .child(text(
                "The same Router instance hosts every page — only the body swaps.",
            ))
            .build(),
    )
}

fn profile_page() -> Element {
    let params = use_params();
    let id = params.get("id").unwrap_or("?").to_owned();
    shell(
        div()
            .style(Style::flex_col().gap(1.0))
            .child(text(format!("User profile #{id}")))
            .child(text(""))
            .child(text(
                "`:id` was captured from the route pattern `/users/:id`.",
            ))
            .child(text(
                "Switch between User 1 and User 2 — the same component re-renders.",
            ))
            .build(),
    )
}

fn not_found_page() -> Element {
    let path = use_route();
    shell(
        div()
            .style(Style::flex_col().gap(1.0).color(Color::rgb(220, 120, 120)))
            .child(text(format!("404 — no route matched {path}")))
            .child(text("Press `h` to go home."))
            .build(),
    )
}

fn app() -> Element {
    Router::new(routes![
        "/" => home_page,
        "/about" => about_page,
        "/users/:id" => profile_page,
    ])
    .initial_path("/")
    .not_found(not_found_page)
    .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou::tui::launch(app)?;
    Ok(())
}
