//! Phase-2 smoke test: keyed list, mouse-driven rows, three-zone layout.
//!
//! Layout:
//!   ┌───────────────────────────────┐
//!   │            T O D O            │  header — bitmap title
//!   ├───────────────────────────────┤
//!   │  ▶ drink water           ✕   │  body — clickable rows + ✕ removes
//!   │    ship phase 2          ✕   │
//!   │    rotate keys           ✕   │
//!   │                              │
//!   ├───────────────────────────────┤
//!   │ Tab/+ add · Bksp pop · r rot │  footer — keybind hints
//!   └───────────────────────────────┘
//!
//! Controls:
//! * Tab — add new task
//! * Backspace — pop last task
//! * `r` — rotate list left
//! * `j` / ↓ — cycle selection
//! * Mouse click on a row — select that row
//! * Mouse click on `✕` — remove that row
//! * `+` toolbar button — add new task

use kou_ui::events::{DomEvent, Key};
use kou_ui::prelude::*;
use kou_ui::style::{AlignItems, Dimension, FontWeight, JustifyContent, Overflow};

const TITLE_FONT: f32 = 8.0;
const HEADER_BG: Color = Color::rgb(80, 30, 80);
const FOOTER_BG: Color = Color::rgb(35, 35, 50);
const APP_BG: Color = Color::rgb(20, 20, 30);
const ROW_BG: Color = Color::rgb(40, 40, 55);
const ROW_BG_HOT: Color = Color::rgb(60, 95, 145);
const REMOVE_BG: Color = Color::rgb(160, 50, 50);
const ADD_BG: Color = Color::rgb(60, 140, 80);

#[derive(Clone, Debug)]
struct Item {
    id: u32,
    label: String,
}

fn row_style(selected: bool) -> Style {
    Style::flex_row()
        .width(Dimension::Percent(100.0))
        .padding(1.0)
        .gap(1.0)
        .background(if selected { ROW_BG_HOT } else { ROW_BG })
        .color(Color::WHITE)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::FlexStart)
}

fn label_style() -> Style {
    Style::flex_row().flex_grow(1.0).color(Color::WHITE)
}

fn remove_button_style() -> Style {
    Style::flex_row()
        .padding(1.0)
        .background(REMOVE_BG)
        .color(Color::WHITE)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
}

fn add_button_style() -> Style {
    Style::flex_row()
        // Wide horizontal hit area, modest vertical — keeps the button
        // inside the header's bitmap-title row without inflating it.
        .padding_x(3.0)
        .padding_y(1.0)
        .background(ADD_BG)
        .color(Color::WHITE)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
}

fn app() -> Element {
    let (items, set_items) = use_state(|| {
        vec![
            Item {
                id: 1,
                label: "drink water".to_owned(),
            },
            Item {
                id: 2,
                label: "ship phase 2".to_owned(),
            },
            Item {
                id: 3,
                label: "rotate keys".to_owned(),
            },
        ]
    });
    let (selected, set_selected) = use_state(|| 0usize);
    // Scroll offset of the body in logical pixels (= terminal rows).
    // The wheel handler nudges it by ±3 per tick to feel native; we
    // clamp against the rendered list height below.
    let (scroll_y, set_scroll_y) = use_state(|| 0f32);

    let add = {
        let set_items = set_items.clone();
        move |_event: &DomEvent<_>| {
            set_items.update(|list| {
                let next = list.iter().map(|item| item.id).max().unwrap_or(0) + 1;
                list.push(Item {
                    id: next,
                    label: format!("task #{next}"),
                });
            });
        }
    };

    let remove_last = {
        let set_items = set_items.clone();
        let set_selected = set_selected.clone();
        move |_event: &DomEvent<_>| {
            set_items.update(|list| {
                list.pop();
            });
            // Keep `selected` in bounds when the list shrinks.
            set_selected.update(|index| {
                if *index > 0 {
                    *index -= 1;
                }
            });
        }
    };

    let rotate = {
        let set_items = set_items.clone();
        move |_event: &DomEvent<_>| {
            set_items.update(|list| {
                if !list.is_empty() {
                    list.rotate_left(1);
                }
            });
        }
    };

    let cycle_selection = {
        let items = items.clone();
        let set_selected = set_selected.clone();
        move |_event: &DomEvent<_>| {
            let length = items.len();
            set_selected.update(move |value| {
                *value = if length == 0 {
                    0
                } else {
                    (*value + 1) % length
                };
            });
        }
    };

    // Compute the actual scrollable range from the current terminal
    // size: the body inner area is `terminal_rows − header − footer −
    // body_padding`. Rows shrink/grow with the window, so `max_scroll`
    // tracks resizes for free on the next render.
    //
    // Block heights, in terminal rows:
    //   * header — bitmap title `font_size = 8` → glyph height 7 + outer
    //     padding 2 = 9 (the `+` button stays inside that height).
    //   * footer — single text line + padding 2 = 3.
    //   * body   — `total − header − footer = total − 12`; its inner
    //     area subtracts its own padding (2) again.
    const ROW_STRIDE: f32 = 6.0;
    const HEADER_HEIGHT: f32 = 11.0;
    const FOOTER_HEIGHT: f32 = 3.0;
    const BODY_PADDING: f32 = 2.0;

    let (_, terminal_rows) = kou_ui::tui::terminal_size();
    let body_inner_height =
        (terminal_rows as f32 - HEADER_HEIGHT - FOOTER_HEIGHT - BODY_PADDING).max(0.0);
    // `content_height` includes a trailing gap so the last row sits a
    // breath above the body edge when fully scrolled.
    let content_height = (items.len() as f32) * ROW_STRIDE;
    // Stop the wheel cold once the last row is at the bottom of the
    // body — no more empty space below.
    let max_scroll = (content_height - body_inner_height).max(0.0);

    // Snap state back to the new bound if the list just shrank below
    // the current offset. Without this the body would render empty
    // after the user removed enough items.
    if *scroll_y > max_scroll {
        set_scroll_y.set(max_scroll);
    }

    let on_key = {
        let add = add.clone();
        let remove_last = remove_last.clone();
        let rotate = rotate.clone();
        let cycle = cycle_selection.clone();
        let set_scroll_y_for_key = set_scroll_y.clone();
        move |event: &DomEvent<_>| {
            let DomEvent::Keyboard(key_event) = event else {
                return;
            };
            // One page ≈ 12 rows, matching roughly two row strides; the
            // exact body height isn't reachable from a callback so this
            // is a friendly constant.
            const PAGE_STRIDE: f32 = 12.0;
            match key_event.key {
                Key::Tab | Key::Char('+') => add(event),
                Key::Backspace => remove_last(event),
                Key::Char('r') => rotate(event),
                Key::Char('j') | Key::ArrowDown => cycle(event),
                Key::PageDown => {
                    set_scroll_y_for_key
                        .update(move |value| *value = (*value + PAGE_STRIDE).min(max_scroll));
                }
                Key::PageUp => {
                    set_scroll_y_for_key
                        .update(move |value| *value = (*value - PAGE_STRIDE).max(0.0));
                }
                _ => (),
            }
        }
    };

    // ── header ─────────────────────────────────────────────────────────
    let header = div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding(1.0)
                .gap(2.0)
                .background(HEADER_BG)
                .color(Color::WHITE)
                .font_size(TITLE_FONT)
                .font_weight(FontWeight::Bold)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::SpaceBetween),
        )
        // No spaces between letters — the bitmap renderer already kerns
        // big glyphs tightly (one logical pixel of gap), so "TODO" is
        // enough to look heavy and compact.
        .child(text("TODO"))
        .child(
            div()
                .style(add_button_style().font_size(TITLE_FONT))
                .on_click(add.clone())
                .child(text("+")),
        );

    // ── body ───────────────────────────────────────────────────────────
    let mut rows: Vec<Element> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let is_selected = *selected == index;
        let item_id = item.id;
        let prefix = if is_selected { "> " } else { "  " };
        let row_label = format!("{prefix}{}", item.label);

        let select_handler = {
            let set_selected = set_selected.clone();
            move |_event: &DomEvent<_>| set_selected.set(index)
        };
        let remove_handler = {
            let set_items = set_items.clone();
            let set_selected = set_selected.clone();
            move |event: &DomEvent<_>| {
                // Stop the click from also reaching the row's select
                // handler — would race the upcoming list mutation.
                let _ = event;
                set_items.update(move |list| {
                    list.retain(|candidate| candidate.id != item_id);
                });
                set_selected.update(move |cursor| {
                    if *cursor > 0 && *cursor >= index {
                        *cursor = cursor.saturating_sub(1);
                    }
                });
            }
        };

        rows.push(
            div()
                .key(item.id.to_string())
                .style(row_style(is_selected))
                .on_click(select_handler)
                .child(div().style(label_style()).child(text(row_label)))
                .child(
                    div()
                        .style(remove_button_style())
                        .on_click(remove_handler)
                        .child(text(" x ")),
                )
                .build(),
        );
    }
    let on_scroll = {
        let set_scroll_y = set_scroll_y.clone();
        move |event: &DomEvent<_>| {
            let DomEvent::Scroll(scroll_event) = event else {
                return;
            };
            // crossterm reports a discrete wheel tick of `±1`; multiply
            // for a feel closer to native trackpad inertia.
            let delta = scroll_event.delta.1 * 3.0;
            set_scroll_y.update(move |value| {
                // Clamp to `[0, max_scroll]` so the wheel stops the
                // moment the last row hits the bottom — no more empty
                // space, no overshoot to claw back.
                *value = (*value + delta).clamp(0.0, max_scroll);
            });
        }
    };

    let body = div()
        .style(
            Style::flex_col()
                .width(Dimension::Percent(100.0))
                // `min_height: 0` together with `flex_grow: 1` lets this
                // flex item occupy *exactly* the space header and footer
                // leave behind — without it the default `min-height: auto`
                // (= content size) would let extra rows push the footer
                // off-screen.
                .min_height(Dimension::Length(0.0))
                .flex_grow(1.0)
                // Rows that don't fit are clipped — keeps the footer
                // visually anchored even when the list overflows.
                .overflow(Overflow::Hidden)
                .scroll_y(*scroll_y)
                .padding(2.0)
                .gap(1.0)
                .background(APP_BG),
        )
        .on_scroll(on_scroll)
        .children(rows);

    // ── footer ─────────────────────────────────────────────────────────
    //
    // `overflow: Scroll` makes the long keybind hint horizontally
    // scrollable — hover the footer and spin the wheel left/right (or
    // use a trackpad with horizontal scroll) to reveal the part that
    // doesn't fit. No `on_scroll` handler needed: the TUI renderer
    // manages the offset itself.
    let footer = div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding(1.0)
                .background(FOOTER_BG)
                .color(Color::rgb(190, 190, 210))
                .overflow(Overflow::Scroll)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::FlexStart),
        )
        .child(text(
            " Tab/+ add | Bksp pop | r rotate | j/↓ cycle | PgUp/PgDn scroll | wheel/trackpad scroll | click row | x removes | Esc quit ",
        ));

    div()
        .style(
            Style::flex_col()
                // .padding(1.0)
                .width(Dimension::Percent(100.0))
                .height(Dimension::Percent(100.0))
                .background(APP_BG)
                .color(Color::WHITE),
        )
        .on_key_down(on_key)
        .child(header)
        .child(body)
        .child(footer)
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou_ui::tui::launch(app)?;
    Ok(())
}
