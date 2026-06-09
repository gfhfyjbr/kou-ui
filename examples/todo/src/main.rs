//! `todo` — the showcase app. Everything the framework can do, on one
//! screen:
//!
//! * **GLSL on the GPU** — the header is a live aurora shader
//!   (`kou-shader` → wgpu → half-block pixmap). Finish every task and it
//!   flips to a rainbow celebration shader.
//! * **Bitmap typography** — the `TODO` title is the built-in 5×7 font
//!   scaled up and packed into half-blocks.
//! * **Timers** — session clock via `use_interval`, the welcome hint
//!   auto-hides via `use_timeout`, toasts fade via
//!   `use_animation_frame_when`.
//! * **Controlled input** — the new-task field is fully controlled
//!   state; `Enter` submits and clears it.
//! * **Mouse everywhere** — checkboxes, priority dots, filter pills,
//!   delete buttons, wheel scrolling.
//!
//! Controls:
//! * Type into the field, **Enter** or **ADD** — add a task.
//! * Click the **checkbox** (or the row) — toggle done.
//! * Click the **priority dot** — cycle ▼ low / ● normal / ▲ high.
//! * **ALL / ACTIVE / DONE** — filter; **CLEAR ✓** removes finished.
//! * **↑ / ↓** — move selection, **Delete** — remove selected
//!   (when the input is empty).
//! * Mouse wheel — scroll the list. **Esc / Ctrl-C** — quit.

use std::time::Instant;

use kou_shader::GlslSource;
use kou_ui::events::{DomEvent, Key};
use kou_ui::prelude::*;
use kou_ui::renderer::AttrName;
use kou_ui::tui::{BORDER_GRADIENT_ATTR_NAME, BorderGradient};
use kou_ui::style::{
    AlignContent, AlignItems, BorderStyle, Dimension, FontWeight, JustifyContent, Overflow,
    Position,
};
use kou_video::{Frame, RenderMode, VideoSource, ascii_video, use_video};

// ── Palette ────────────────────────────────────────────────────────────────

const APP_BG: Color = Color::rgb(11, 13, 21);
const PANEL_BG: Color = Color::rgb(20, 24, 36);
const ROW_BG: Color = Color::rgb(27, 32, 47);
const ROW_BG_HOT: Color = Color::rgb(43, 58, 90);
const ROW_BG_DONE: Color = Color::rgb(20, 26, 34);
const TEXT_DIM: Color = Color::rgb(120, 130, 155);
const ACCENT: Color = Color::rgb(122, 182, 255);
const GOLD: Color = Color::rgb(255, 200, 80);
const DANGER: Color = Color::rgb(220, 85, 85);
const OK_GREEN: Color = Color::rgb(80, 205, 130);

// ── Header shaders ─────────────────────────────────────────────────────────

/// Northern lights over a starfield — the everyday header.
const AURORA: &str = r#"
float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    float t = iTime * 0.4;
    float w = sin(uv.x * 6.0 + t * 2.0) * 0.10
            + sin(uv.x * 11.0 - t * 1.4) * 0.06
            + sin(uv.x * 23.0 + t * 0.7) * 0.025;
    float b1 = uv.y - 0.55 - w;
    float b2 = uv.y - 0.34 - w * 1.7;
    vec3 col = vec3(0.012, 0.02, 0.07);
    col += vec3(0.05, 0.85, 0.45) * exp(-b1 * b1 * 22.0);
    col += vec3(0.15, 0.35, 0.95) * exp(-b2 * b2 * 30.0) * 0.85;
    col += vec3(0.6, 0.2, 0.8) * exp(-(uv.y - 0.75 - w * 0.5) * (uv.y - 0.75 - w * 0.5) * 40.0) * 0.4;
    float star = step(0.9965, hash(floor(fragCoord.xy)));
    col += vec3(star) * (0.4 + 0.4 * sin(iTime * 3.0 + fragCoord.x));
    fragColor = vec4(col, 1.0);
}
"#;

/// Rainbow sweep + sparkles — shown while every task is done.
const CELEBRATION: &str = r#"
float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    float t = iTime;
    float v = sin(uv.x * 8.0 + t * 3.0) + sin((uv.x + uv.y) * 6.0 - t * 2.0);
    vec3 col = 0.55 + 0.45 * cos(6.2831853 * (uv.x + v * 0.08 + vec3(0.0, 0.33, 0.67)) + t * 2.0);
    float sparkle = step(0.992, hash(floor(fragCoord.xy + t * 25.0)));
    fragColor = vec4(col * (0.6 + 0.4 * uv.y) + sparkle, 1.0);
}
"#;

/// CPU fallback when no GPU adapter exists (bare containers, CI): a slow
/// two-tone gradient wash so the header never renders as a black hole.
struct GradientWash {
    phase: u32,
}

impl VideoSource for GradientWash {
    fn dimensions(&self) -> (u32, u32) {
        (128, 32)
    }

    fn next_frame(&mut self) -> Option<Frame> {
        let (w, h) = self.dimensions();
        let t = self.phase as f32 * 0.05;
        self.phase = self.phase.wrapping_add(1);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let u = x as f32 / w as f32;
                let v = y as f32 / h as f32;
                let s = 0.5 + 0.5 * (u * 6.0 + t).sin() * (1.0 - v);
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = (20.0 + 60.0 * s) as u8;
                rgba[i + 1] = (40.0 + 140.0 * s * (1.0 - v)) as u8;
                rgba[i + 2] = (80.0 + 120.0 * (1.0 - s) * v) as u8;
                rgba[i + 3] = 255;
            }
        }
        Some(Frame {
            width: w,
            height: h,
            rgba,
            delay_ms: 50,
        })
    }

    fn reset(&mut self) {
        self.phase = 0;
    }
}

// ── Model ──────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Priority {
    Low,
    Normal,
    High,
}

impl Priority {
    fn next(self) -> Self {
        match self {
            Self::Low => Self::Normal,
            Self::Normal => Self::High,
            Self::High => Self::Low,
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::Low => " ▼ ",
            Self::Normal => " ● ",
            Self::High => " ▲ ",
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Low => Color::rgb(110, 140, 255),
            Self::Normal => OK_GREEN,
            Self::High => Color::rgb(255, 105, 95),
        }
    }
}

#[derive(Clone, Debug)]
struct Item {
    id: u32,
    label: String,
    done: bool,
    priority: Priority,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Filter {
    All,
    Active,
    Done,
}

impl Filter {
    fn admits(self, item: &Item) -> bool {
        match self {
            Self::All => true,
            Self::Active => !item.done,
            Self::Done => item.done,
        }
    }
}

fn seed_items() -> Vec<Item> {
    let task = |id: u32, label: &str, done: bool, priority: Priority| Item {
        id,
        label: label.to_owned(),
        done,
        priority,
    };
    vec![
        task(1, "ship kou-shader to main", false, Priority::High),
        task(2, "render GLSL in a terminal (!)", true, Priority::High),
        task(3, "try the braille pixmap mode", false, Priority::Normal),
        task(4, "drink water", false, Priority::Low),
        task(5, "finish every task → rainbow", false, Priority::Normal),
    ]
}

// ── Small UI helpers ───────────────────────────────────────────────────────

fn pill(label: String, bg: Color, fg: Color, on_click: impl Fn(&DomEvent<HostId>) + 'static) -> Element {
    button()
        .style(
            Style::flex_row()
                .padding_x(2.0)
                .padding_y(1.0)
                .background(bg)
                .color(fg)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center),
        )
        .on_click(on_click)
        .child(text(label))
        .build()
}

fn fmt_mm_ss(total: u32) -> String {
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// Smooth rainbow: the hue at `t` turns around the colour wheel (wraps).
/// Drive `t` from the 60 fps animation-frame phase and the gradient crawls
/// continuously instead of stepping.
fn rainbow_at(t: f32) -> Color {
    let h = t.rem_euclid(1.0) * 360.0;
    let c = 0.85f32; // chroma — slightly soft so it sits well on the dark theme
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = 1.0 - c;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color::rgb(
        ((r + m) * 255.0) as u8,
        ((g + m) * 255.0) as u8,
        ((b + m) * 255.0) as u8,
    )
}

type HostId = kou_ui::renderer::HostId;

// ── Root component ─────────────────────────────────────────────────────────

fn app() -> Element {
    let (items, set_items) = use_state(seed_items);
    let (selected, set_selected) = use_state(|| 0usize);
    let (scroll_y, set_scroll_y) = use_state(|| 0f32);
    let (filter, set_filter) = use_state(|| Filter::All);
    let (draft, set_draft) = use_state(String::new);
    let (toast, set_toast) = use_state(|| Option::<(String, Instant)>::None);
    let (show_tip, set_show_tip) = use_state(|| true);
    let (session_secs, set_session_secs) = use_state(|| 0u32);
    let next_id = use_ref(|| items.iter().map(|i| i.id).max().unwrap_or(0) + 1);

    // ── timers: the new hooks at work ───────────────────────────────────
    // One wake-up per second for the session clock…
    use_interval(1000, move || set_session_secs.update(|s| *s += 1));
    // …one shot to retire the welcome hint…
    use_timeout(8000, move || set_show_tip.set(false));
    // …and a frame loop that only runs while a toast is visible.
    {
        let toast_snapshot = toast.clone();
        let set_toast = set_toast.clone();
        use_animation_frame_when(toast.is_some(), move |_| {
            if let Some((_, born)) = toast_snapshot.get()
                && born.elapsed().as_millis() > 2200
            {
                set_toast.set(None);
            }
        });
    }

    // ── derived stats ───────────────────────────────────────────────────
    let total = items.len();
    let done = items.iter().filter(|i| i.done).count();
    let all_done = total > 0 && done == total;
    let progress = if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    };

    // 60 fps rainbow phase — the frame loop only runs while the
    // celebration is on, idle apps stay idle.
    let (rainbow_phase, set_rainbow_phase) = use_state(|| 0f32);
    {
        let set_phase = set_rainbow_phase.clone();
        use_animation_frame_when(all_done, move |elapsed_ms| {
            // One full lap around the hue circle / border loop every 2 s.
            set_phase.set((elapsed_ms / 2000.0) as f32);
        });
    }

    // ── header shader (GPU, with CPU fallback) ──────────────────────────
    let aurora = use_video(|| -> Box<dyn VideoSource> {
        match GlslSource::new(AURORA, 512, 96) {
            Ok(source) => Box::new(source),
            Err(_) => Box::new(GradientWash { phase: 0 }),
        }
    });
    let party = use_video(|| -> Box<dyn VideoSource> {
        match GlslSource::new(CELEBRATION, 512, 96) {
            Ok(source) => Box::new(source),
            Err(_) => Box::new(GradientWash { phase: 1000 }),
        }
    });
    let header_source = if all_done { party } else { aurora };

    // ── actions ─────────────────────────────────────────────────────────
    let notify = {
        let set_toast = set_toast.clone();
        move |message: String| set_toast.set(Some((message, Instant::now())))
    };

    let add_task = {
        let draft = draft.clone();
        let set_items = set_items.clone();
        let set_draft = set_draft.clone();
        let next_id = next_id.clone();
        let notify = notify.clone();
        move || {
            let label = draft.trim().to_owned();
            if label.is_empty() {
                return;
            }
            let id = {
                let mut counter = next_id.borrow_mut();
                let id = *counter;
                *counter += 1;
                id
            };
            set_items.update(move |list| {
                list.push(Item {
                    id,
                    label,
                    done: false,
                    priority: Priority::Normal,
                });
            });
            set_draft.set(String::new());
            notify("added ✦".to_owned());
        }
    };

    let clear_done = {
        let set_items = set_items.clone();
        let set_selected = set_selected.clone();
        let notify = notify.clone();
        move |_event: &DomEvent<HostId>| {
            set_items.update(|list| list.retain(|item| !item.done));
            set_selected.set(0);
            notify("cleared ✓".to_owned());
        }
    };

    // ── visible rows under the current filter ───────────────────────────
    let visible: Vec<&Item> = items.iter().filter(|item| filter.admits(item)).collect();
    let visible_len = visible.len();
    if *selected >= visible_len && visible_len > 0 {
        set_selected.set(visible_len - 1);
    }

    // ── scrolling maths (see the original example for the derivation) ───
    const ROW_STRIDE: f32 = 5.0;
    const CHROME_ROWS: f32 = 26.0;
    let (term_cols, term_rows) = kou_ui::tui::terminal_size();
    let body_inner = (term_rows as f32 - CHROME_ROWS).max(4.0);
    let max_scroll = (visible_len as f32 * ROW_STRIDE - body_inner).max(0.0);
    if *scroll_y > max_scroll {
        set_scroll_y.set(max_scroll);
    }

    // ── global keys ─────────────────────────────────────────────────────
    let on_key = {
        let set_selected = set_selected.clone();
        let set_items = set_items.clone();
        let draft = draft.clone();
        let visible_ids: Vec<u32> = visible.iter().map(|item| item.id).collect();
        let selected_now = *selected;
        let notify = notify.clone();
        move |event: &DomEvent<HostId>| {
            let DomEvent::Keyboard(key_event) = event else {
                return;
            };
            match key_event.key {
                Key::ArrowUp => set_selected.update(|index| *index = index.saturating_sub(1)),
                Key::ArrowDown => {
                    let last = visible_ids.len().saturating_sub(1);
                    set_selected.update(move |index| *index = (*index + 1).min(last));
                }
                // Delete the selected row — only when the input is empty,
                // so forward-delete inside the field keeps working.
                Key::Delete if draft.is_empty() => {
                    if let Some(&id) = visible_ids.get(selected_now) {
                        set_items.update(move |list| list.retain(|item| item.id != id));
                        notify("deleted ✕".to_owned());
                    }
                }
                _ => (),
            }
        }
    };

    // ── header: the GLSL strip *is* the header ──────────────────────────
    //
    // The shader fills the whole band edge to edge; the title, clock and
    // stats are painted straight onto the running pixels through an
    // absolutely-positioned overlay. None of the overlay nodes carry a
    // background, so every cell a glyph doesn't claim keeps showing the
    // shader underneath — including the off-pixels inside the bitmap
    // letters.
    const HEADER_ROWS: u32 = 8;
    let strip_cols = (term_cols as u32).saturating_sub(4).max(16);
    let shader_strip = ascii_video(header_source)
        .cols(strip_cols)
        .rows(HEADER_ROWS)
        .mode(RenderMode::HalfBlock)
        .fps(24.0)
        .quantize(6)
        .looping(true)
        .playing(true)
        .build();

    // Bitmap "TODO": one ACCENT run normally; one letter per element with
    // crawling rainbow colours while everything is done.
    let title: Element = if all_done {
        let mut letters = div().style(
            Style::flex_row()
                .gap(1.0)
                .align_items(AlignItems::Center),
        );
        for (i, ch) in "TODO".chars().enumerate() {
            letters = letters.child(
                div()
                    .style(
                        Style::new()
                            .font_size(8.0)
                            .font_weight(FontWeight::Bold)
                            .color(rainbow_at(*rainbow_phase + i as f32 * 0.12)),
                    )
                    .child(text(ch.to_string())),
            );
        }
        letters.build()
    } else {
        div()
            .style(
                Style::flex_row()
                    .font_size(8.0)
                    .font_weight(FontWeight::Bold)
                    .color(ACCENT),
            )
            .child(text("TODO"))
            .build()
    };

    let stats_block = div()
        .style(
            Style::flex_col()
                .align_items(AlignItems::FlexEnd)
                .justify_content(JustifyContent::Center),
        )
        .child(
            div()
                .style(Style::new().color(Color::WHITE).font_weight(FontWeight::Bold))
                .child(text(format!("session {}", fmt_mm_ss(*session_secs)))),
        )
        .child(
            div()
                .style(Style::new().color(Color::rgb(190, 200, 220)))
                .child(text(format!("✔ {done}/{total} done"))),
        )
        .child(
            div()
                .style(Style::new().color(if all_done { GOLD } else { Color::rgb(190, 200, 220) }))
                .child(text(if all_done {
                    "★ ALL DONE ★".to_owned()
                } else {
                    format!("{} task(s) left", total - done)
                })),
        )
        .build();

    // Semi-transparent scrim behind each overlay block: `tint_rect`
    // darkens the shader pixels underneath without erasing them, so the
    // text reads cleanly while the aurora keeps moving behind it.
    let scrim = |content: Element| -> Element {
        div()
            .style(
                Style::flex_row()
                    .padding_x(1.0)
                    .background(Color::rgba(5, 7, 14, 170))
                    .align_items(AlignItems::Center),
            )
            .child(content)
            .build()
    };

    let overlay = div()
        .style(
            Style::flex_row()
                .position(Position::Absolute)
                .inset(0.0)
                .padding_x(2.0)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::SpaceBetween),
        )
        .child(scrim(title))
        .child(scrim(stats_block))
        .build();

    let header = div()
        .style(
            Style::flex_col()
                .width(Dimension::Percent(100.0))
                .align_items(AlignItems::Center),
        )
        .child(shader_strip)
        .child(overlay)
        .build();

    // ── input row ───────────────────────────────────────────────────────
    let on_draft_input = {
        let set_draft = set_draft.clone();
        std::rc::Rc::new(move |event: &DomEvent<HostId>| {
            if let DomEvent::Input(input_event) = event {
                set_draft.set(input_event.value.clone());
            }
        }) as std::rc::Rc<dyn Fn(&DomEvent<HostId>)>
    };
    let on_draft_keys = {
        let add_task = add_task.clone();
        move |event: &DomEvent<HostId>| {
            if let DomEvent::Keyboard(key_event) = event
                && matches!(key_event.key, Key::Enter)
            {
                add_task();
            }
        }
    };
    let input_row = div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding_x(1.0)
                .gap(2.0)
                .align_items(AlignItems::Center),
        )
        .child(
            div()
                .style(Style::flex_row().flex_grow(1.0))
                .child(
                    input()
                        .text()
                        // `.style` replaces the user-agent look entirely,
                        // so this re-states the framed-field recipe with a
                        // full-width stretch and the app's palette.
                        .style(
                            Style::flex_row()
                                .width(Dimension::Percent(100.0))
                                .min_height(Dimension::Length(3.0))
                                .padding_x(2)
                                .padding_y(2)
                                .padding_bottom(3)
                                .background(Color::rgb(26, 31, 48))
                                .color(Color::WHITE)
                                .border_style(BorderStyle::Tab)
                                .border_color(Color::rgb(62, 78, 115))
                                .align_content(AlignContent::Center)
                                .justify_content(JustifyContent::Center),
                        )
                        .placeholder("what needs doing? · Enter to add")
                        .value((*draft).clone())
                        .on(EventKind::Input, on_draft_input)
                        .on_key_down(on_draft_keys)
                        .aria_label("New task"),
                ),
        )
        .child(pill("ADD".to_owned(), OK_GREEN, Color::rgb(10, 30, 16), {
            let add_task = add_task.clone();
            move |_event: &DomEvent<HostId>| add_task()
        }))
        .build();

    // ── filter bar ──────────────────────────────────────────────────────
    let filter_btn = |label: &str, value: Filter, count: usize| -> Element {
        let active = *filter == value;
        let bg = if active { ACCENT } else { ROW_BG };
        let fg = if active { Color::rgb(8, 16, 30) } else { TEXT_DIM };
        let set_filter = set_filter.clone();
        let set_selected = set_selected.clone();
        pill(format!("{label} {count}"), bg, fg, move |_| {
            set_filter.set(value);
            set_selected.set(0);
        })
    };
    let filter_bar = div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding_x(1.0)
                .gap(2.0)
                .align_items(AlignItems::Center),
        )
        .child(filter_btn("ALL", Filter::All, total))
        .child(filter_btn("ACTIVE", Filter::Active, total - done))
        .child(filter_btn("DONE", Filter::Done, done))
        .child(div().style(Style::new().flex_grow(1.0)).build())
        .child(pill("CLEAR ✓".to_owned(), ROW_BG, DANGER, clear_done))
        .build();

    // ── task list ───────────────────────────────────────────────────────
    let mut rows: Vec<Element> = Vec::new();
    for (index, item) in visible.iter().enumerate() {
        let id = item.id;
        let is_selected = index == *selected;
        let row_bg = if is_selected {
            ROW_BG_HOT
        } else if item.done {
            ROW_BG_DONE
        } else {
            ROW_BG
        };

        let toggle = {
            let set_items = set_items.clone();
            let notify = notify.clone();
            let was_done = item.done;
            move |_event: &DomEvent<HostId>| {
                set_items.update(move |list| {
                    if let Some(it) = list.iter_mut().find(|it| it.id == id) {
                        it.done = !it.done;
                    }
                });
                if !was_done {
                    notify("done ✓".to_owned());
                }
            }
        };
        let cycle_priority = {
            let set_items = set_items.clone();
            move |_event: &DomEvent<HostId>| {
                set_items.update(move |list| {
                    if let Some(it) = list.iter_mut().find(|it| it.id == id) {
                        it.priority = it.priority.next();
                    }
                });
            }
        };
        let remove = {
            let set_items = set_items.clone();
            move |_event: &DomEvent<HostId>| {
                set_items.update(move |list| list.retain(|it| it.id != id));
            }
        };
        let select = {
            let set_selected = set_selected.clone();
            move |_event: &DomEvent<HostId>| set_selected.set(index)
        };

        let label_color = if item.done { TEXT_DIM } else { Color::WHITE };
        let label_text = if item.done {
            format!("✓ {}", item.label)
        } else {
            item.label.clone()
        };

        rows.push(
            div()
                .key(id.to_string())
                .style(
                    Style::flex_row()
                        .width(Dimension::Percent(100.0))
                        .padding_x(1.0)
                        .gap(1.0)
                        .background(row_bg)
                        .align_items(AlignItems::Center),
                )
                .on_click(select)
                .child(
                    input()
                        .checkbox()
                        .checked(item.done)
                        .on_click(toggle)
                        .aria_label("Toggle task"),
                )
                .child(
                    div()
                        .style(Style::new().color(item.priority.color()))
                        .on_click(cycle_priority)
                        .child(text(item.priority.glyph())),
                )
                .child(
                    div()
                        .style(Style::flex_row().flex_grow(1.0).color(label_color))
                        .child(text(label_text)),
                )
                .child(
                    div()
                        .style(Style::new().color(DANGER))
                        .on_click(remove)
                        .child(text(" ✕ ")),
                )
                .build(),
        );
    }
    if rows.is_empty() {
        rows.push(
            div()
                .style(
                    Style::flex_row()
                        .width(Dimension::Percent(100.0))
                        .padding(2.0)
                        .color(TEXT_DIM)
                        .justify_content(JustifyContent::Center),
                )
                .child(text(match *filter {
                    Filter::Done => "nothing finished yet — get to work ▲",
                    _ => "empty — type above and hit Enter",
                }))
                .build(),
        );
    }

    let on_scroll = {
        let set_scroll_y = set_scroll_y.clone();
        move |event: &DomEvent<HostId>| {
            let DomEvent::Scroll(scroll_event) = event else {
                return;
            };
            let delta = scroll_event.delta.1 * 3.0;
            set_scroll_y.update(move |value| *value = (*value + delta).clamp(0.0, max_scroll));
        }
    };
    let list_panel_style = Style::flex_col()
        .width(Dimension::Percent(100.0))
        .min_height(Dimension::Length(0.0))
        .flex_grow(1.0)
        .overflow(Overflow::Hidden)
        .scroll_y(*scroll_y)
        .padding(1.0)
        .gap(1.0)
        .background(PANEL_BG)
        .border(1.0)
        .border_style(BorderStyle::Round)
        .border_color(Color::rgb(50, 60, 85));
    let mut list_panel = div().style(list_panel_style).on_scroll(on_scroll);
    if all_done {
        // Cell-level rainbow that travels *around* the rim at 60 fps —
        // a `BorderGradient` post-pass, not four solid edges.
        list_panel = list_panel.attr(
            AttrName::Custom(BORDER_GRADIENT_ATTR_NAME),
            BorderGradient {
                stops: (0..6).map(|i| rainbow_at(i as f32 / 6.0)).collect(),
                phase: -*rainbow_phase, // negative ⇒ crawls clockwise
            }
            .attach(),
        );
    }
    let list_panel = list_panel.children(rows).build();

    // ── progress bar ────────────────────────────────────────────────────
    // Accent fill like the rest of the chrome; at 100% the bar turns into
    // crawling rainbow segments to match the celebration border/title.
    let fill: Element = if all_done {
        // Many narrow segments, each sampling the smooth hue ramp at its
        // own offset — at 60 fps the spectrum flows along the bar.
        const SEGMENTS: u32 = 24;
        let mut segments = div().style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .height(1.0),
        );
        for i in 0..SEGMENTS {
            segments = segments.child(
                div()
                    .style(
                        Style::new()
                            .width(Dimension::Percent(100.0 / SEGMENTS as f32))
                            .height(1.0)
                            .background(rainbow_at(i as f32 / SEGMENTS as f32 - *rainbow_phase)),
                    )
                    .build(),
            );
        }
        segments.build()
    } else {
        div()
            .style(
                Style::new()
                    .width(Dimension::Percent(progress * 100.0))
                    .height(1.0)
                    .background(ACCENT),
            )
            .build()
    };
    let pct_color = if all_done {
        rainbow_at(*rainbow_phase)
    } else {
        ACCENT
    };
    let progress_bar = div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding_x(1.0)
                .gap(2.0)
                .align_items(AlignItems::Center),
        )
        .child(
            div()
                .style(
                    Style::flex_row()
                        .flex_grow(1.0)
                        .height(1.0)
                        .background(Color::rgb(30, 35, 52)),
                )
                .child(fill),
        )
        .child(
            div()
                .style(Style::new().color(pct_color).font_weight(FontWeight::Bold))
                .child(text(format!("{:>3}%", (progress * 100.0).round() as u32))),
        )
        .build();

    // ── toast + tip + footer ────────────────────────────────────────────
    let status_line: Element = if let Some((message, _)) = &*toast {
        div()
            .style(
                Style::flex_row()
                    .padding_x(2.0)
                    .background(ACCENT)
                    .color(Color::rgb(8, 16, 30))
                    .font_weight(FontWeight::Bold),
            )
            .child(text(message.clone()))
            .build()
    } else if *show_tip {
        div()
            .style(Style::flex_row().padding_x(1.0).color(GOLD))
            .child(text(
                "tip: click the priority dot to cycle ▼ ● ▲ — this hint self-destructs in 8s (use_timeout)",
            ))
            .build()
    } else {
        div().build()
    };

    let footer = div()
        .style(
            Style::flex_row()
                .width(Dimension::Percent(100.0))
                .padding_x(1.0)
                .color(TEXT_DIM)
                .overflow(Overflow::Scroll),
        )
        .child(text(
            " Enter add · click ✓/dot/✕ · ↑↓ select · Del remove · wheel scroll · Esc quit ",
        ))
        .build();

    // ── compose ─────────────────────────────────────────────────────────
    div()
        .style(
            Style::flex_col()
                .width(Dimension::Percent(100.0))
                .height(Dimension::Percent(100.0))
                .padding(1.0)
                .gap(1.0)
                .background(APP_BG)
                .color(Color::WHITE),
        )
        .on_key_down(on_key)
        .child(header)
        .child(input_row)
        .child(filter_bar)
        .child(list_panel)
        .child(progress_bar)
        .child(status_line)
        .child(footer)
        .build()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    kou_ui::tui::launch(app)?;
    Ok(())
}
