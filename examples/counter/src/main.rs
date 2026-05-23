use kou_ui::prelude::*;
use kou_ui::style::{AlignItems, JustifyContent};

const FONT_SIZE: f32 = 8.0;

fn button_style(bg: Color) -> Style {
    Style::flex_row()
        .padding(2.0)
        .background(bg)
        .color(Color::WHITE)
        .font_size(FONT_SIZE)
        .justify_content(JustifyContent::Center)
        .align_items(AlignItems::Center)
}

fn counter() -> Element {
    let (count, set_count) = use_state(|| 0i32);

    div()
        .style(
            Style::flex_row()
                .gap(2.0)
                .padding(1.0)
                .align_items(AlignItems::Center),
        )
        .child(
            button()
                .style(button_style(Color::rgb(180, 60, 60)))
                .on_click({
                    let set_count = set_count.clone();
                    move |_| set_count.update(|n| *n -= 1)
                })
                .child(text("-")),
        )
        .child(
            div()
                .style(
                    Style::new()
                        .padding(2.0)
                        .color(Color::rgb(220, 220, 220))
                        .font_size(FONT_SIZE),
                )
                .child(text(format!("{}", *count))),
        )
        .child(
            button()
                .style(button_style(Color::rgb(60, 140, 80)))
                .on_click(move |_| set_count.update(|n| *n += 1))
                .child(text("+")),
        )
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou_ui::tui::launch(counter)?;
    Ok(())
}
