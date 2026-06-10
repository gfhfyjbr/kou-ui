//! Thin wrapper over `taffy` that converts [`kou_style::Style`] into
//! [`taffy::Style`] and re-exports the parts of `taffy` we use.

#![deny(missing_debug_implementations)]

pub use taffy::{
    AvailableSpace, Layout, NodeId as TaffyNodeId, Rect, Size, TaffyError, TaffyResult, TaffyTree,
};

use kou_style::{
    AlignContent, AlignItems, AlignSelf, AspectRatio, BorderEdges, BorderSide, BorderStyle,
    BoxSizing, CalcExpr, Dimension, DimensionAuto, Display, Edges, FlexDirection, FlexWrap,
    GapSize, GridAutoFlow, GridLine, JustifyContent, JustifyItems, JustifySelf, Overflow,
    OverflowAxis, Position, Style, TrackList, TrackSize,
};

/// Try to resolve a `calc()` expression to an absolute pixel value.
/// Returns `None` as soon as any operand needs a resolution context
/// (percentages, font/viewport units, ...).
fn eval_calc_px(e: &CalcExpr) -> Option<f32> {
    match e {
        CalcExpr::Value(d) => match d {
            Dimension::Length(v) | Dimension::Px(v) => Some(*v),
            _ => None,
        },
        CalcExpr::Add(a, b) => Some(eval_calc_px(a)? + eval_calc_px(b)?),
        CalcExpr::Sub(a, b) => Some(eval_calc_px(a)? - eval_calc_px(b)?),
        CalcExpr::Mul(a, k) => Some(eval_calc_px(a)? * k),
        CalcExpr::Div(a, k) => Some(eval_calc_px(a)? / k),
        CalcExpr::Min(xs) => xs
            .iter()
            .map(eval_calc_px)
            .try_fold(f32::INFINITY, |m, v| Some(m.min(v?))),
        CalcExpr::Max(xs) => xs
            .iter()
            .map(eval_calc_px)
            .try_fold(f32::NEG_INFINITY, |m, v| Some(m.max(v?))),
        // CSS clamp() is `max(lo, min(v, hi))` — deliberately not
        // `f32::clamp`, which panics when `lo > hi`.
        CalcExpr::Clamp(lo, v, hi) => {
            Some(eval_calc_px(v)?.min(eval_calc_px(hi)?).max(eval_calc_px(lo)?))
        }
    }
}

/// Convert a `kou_style::Dimension` to `taffy::Dimension`. Absolute
/// `calc()` expressions are evaluated here; units the layout engine
/// doesn't natively know (font/viewport/container) fall back to
/// `auto` — refining that requires a resolution context (current font
/// size, viewport) and lives in a later phase. `auto` keeps content
/// visible instead of collapsing the box to a zero-size one.
fn dim_to_taffy(d: &Dimension) -> taffy::Dimension {
    match d {
        Dimension::Length(v) | Dimension::Px(v) => taffy::Dimension::length(*v),
        Dimension::Percent(p) => taffy::Dimension::percent(p / 100.0),
        Dimension::Auto => taffy::Dimension::auto(),
        Dimension::Calc(e) => match eval_calc_px(e) {
            Some(v) => taffy::Dimension::length(v),
            None => taffy::Dimension::auto(),
        },
        _ => taffy::Dimension::auto(),
    }
}

fn opt_dim_to_taffy(d: Option<&Dimension>) -> taffy::Dimension {
    match d {
        Some(d) => dim_to_taffy(d),
        None => taffy::Dimension::auto(),
    }
}

/// `Dimension` → `taffy::LengthPercentage` (no `auto`, used for
/// padding / border / gap).
fn dim_to_lp(d: &Dimension) -> taffy::LengthPercentage {
    match d {
        Dimension::Length(v) | Dimension::Px(v) => taffy::LengthPercentage::length(*v),
        Dimension::Percent(p) => taffy::LengthPercentage::percent(p / 100.0),
        // `Auto` isn't valid for padding/border in CSS; flatten to 0.
        Dimension::Auto => taffy::LengthPercentage::length(0.0),
        _ => taffy::LengthPercentage::length(0.0),
    }
}

/// `DimensionAuto` → `taffy::LengthPercentageAuto` (margin / inset).
fn dim_auto_to_lpa(d: &DimensionAuto) -> taffy::LengthPercentageAuto {
    match d {
        DimensionAuto::Auto => taffy::LengthPercentageAuto::auto(),
        DimensionAuto::Value(v) => match v {
            Dimension::Length(x) | Dimension::Px(x) => taffy::LengthPercentageAuto::length(*x),
            Dimension::Percent(p) => taffy::LengthPercentageAuto::percent(p / 100.0),
            Dimension::Auto => taffy::LengthPercentageAuto::auto(),
            _ => taffy::LengthPercentageAuto::length(0.0),
        },
    }
}

fn overflow_axis_to_taffy(o: OverflowAxis) -> taffy::Overflow {
    match o {
        OverflowAxis::Visible => taffy::Overflow::Visible,
        OverflowAxis::Hidden | OverflowAxis::Clip => taffy::Overflow::Hidden,
        OverflowAxis::Scroll | OverflowAxis::Auto => taffy::Overflow::Scroll,
        _ => taffy::Overflow::Visible,
    }
}

fn align_items_to_taffy(a: AlignItems) -> taffy::AlignItems {
    match a {
        AlignItems::Stretch | AlignItems::Normal => taffy::AlignItems::Stretch,
        AlignItems::FlexStart | AlignItems::Start => taffy::AlignItems::FlexStart,
        AlignItems::FlexEnd | AlignItems::End => taffy::AlignItems::FlexEnd,
        AlignItems::Center => taffy::AlignItems::Center,
        AlignItems::Baseline | AlignItems::FirstBaseline | AlignItems::LastBaseline => {
            taffy::AlignItems::Baseline
        }
        _ => taffy::AlignItems::Stretch,
    }
}

fn align_self_to_taffy(a: AlignSelf) -> taffy::AlignItems {
    match a {
        AlignSelf::FlexStart | AlignSelf::Start => taffy::AlignItems::FlexStart,
        AlignSelf::FlexEnd | AlignSelf::End => taffy::AlignItems::FlexEnd,
        AlignSelf::Center => taffy::AlignItems::Center,
        AlignSelf::Stretch | AlignSelf::Normal => taffy::AlignItems::Stretch,
        AlignSelf::Baseline | AlignSelf::FirstBaseline | AlignSelf::LastBaseline => {
            taffy::AlignItems::Baseline
        }
        AlignSelf::Auto => taffy::AlignItems::Stretch,
        _ => taffy::AlignItems::Stretch,
    }
}

fn align_content_to_taffy(a: AlignContent) -> taffy::AlignContent {
    match a {
        AlignContent::FlexStart | AlignContent::Start => taffy::AlignContent::FlexStart,
        AlignContent::FlexEnd | AlignContent::End => taffy::AlignContent::FlexEnd,
        AlignContent::Center => taffy::AlignContent::Center,
        AlignContent::Stretch | AlignContent::Normal => taffy::AlignContent::Stretch,
        AlignContent::SpaceBetween => taffy::AlignContent::SpaceBetween,
        AlignContent::SpaceAround => taffy::AlignContent::SpaceAround,
        AlignContent::SpaceEvenly => taffy::AlignContent::SpaceEvenly,
        AlignContent::Baseline => taffy::AlignContent::Stretch,
        _ => taffy::AlignContent::Stretch,
    }
}

fn justify_self_to_taffy(j: JustifySelf) -> taffy::AlignItems {
    match j {
        JustifySelf::FlexStart | JustifySelf::Start | JustifySelf::Left => {
            taffy::AlignItems::FlexStart
        }
        JustifySelf::FlexEnd | JustifySelf::End | JustifySelf::Right => taffy::AlignItems::FlexEnd,
        JustifySelf::Center => taffy::AlignItems::Center,
        JustifySelf::Stretch | JustifySelf::Normal => taffy::AlignItems::Stretch,
        JustifySelf::Auto => taffy::AlignItems::Stretch,
        _ => taffy::AlignItems::Stretch,
    }
}

fn justify_items_to_taffy(j: JustifyItems) -> taffy::AlignItems {
    match j {
        JustifyItems::FlexStart | JustifyItems::Start | JustifyItems::Left => {
            taffy::AlignItems::FlexStart
        }
        JustifyItems::FlexEnd | JustifyItems::End | JustifyItems::Right => {
            taffy::AlignItems::FlexEnd
        }
        JustifyItems::Center => taffy::AlignItems::Center,
        JustifyItems::Stretch | JustifyItems::Normal => taffy::AlignItems::Stretch,
        JustifyItems::Baseline => taffy::AlignItems::Baseline,
        _ => taffy::AlignItems::Stretch,
    }
}

fn aspect_ratio_to_taffy(r: AspectRatio) -> Option<f32> {
    match r {
        AspectRatio::Auto => None,
        AspectRatio::Ratio(w, h) if h > 0.0 => Some(w / h),
        _ => None,
    }
}

fn overflow_to_taffy(o: Overflow) -> taffy::Overflow {
    match o {
        Overflow::Visible => taffy::Overflow::Visible,
        Overflow::Hidden => taffy::Overflow::Hidden,
        Overflow::Scroll => taffy::Overflow::Scroll,
    }
}

// ── Grid ───────────────────────────────────────────────────────────────

/// `Dimension` → taffy *min* track sizing function. `fr` has no "min"
/// meaning (CSS treats a bare `fr` as `minmax(auto, fr)`), so it and
/// every other unresolvable unit fall back to `auto`.
fn min_track_to_taffy(d: &Dimension) -> taffy::MinTrackSizingFunction {
    match d {
        Dimension::Length(v) | Dimension::Px(v) => taffy::MinTrackSizingFunction::length(*v),
        Dimension::Percent(p) => taffy::MinTrackSizingFunction::percent(p / 100.0),
        Dimension::MinContent => taffy::MinTrackSizingFunction::min_content(),
        Dimension::MaxContent => taffy::MinTrackSizingFunction::max_content(),
        Dimension::Calc(e) => match eval_calc_px(e) {
            Some(v) => taffy::MinTrackSizingFunction::length(v),
            None => taffy::MinTrackSizingFunction::auto(),
        },
        _ => taffy::MinTrackSizingFunction::auto(),
    }
}

/// `Dimension` → taffy *max* track sizing function.
fn max_track_to_taffy(d: &Dimension) -> taffy::MaxTrackSizingFunction {
    match d {
        Dimension::Length(v) | Dimension::Px(v) => taffy::MaxTrackSizingFunction::length(*v),
        Dimension::Percent(p) => taffy::MaxTrackSizingFunction::percent(p / 100.0),
        Dimension::Fr(f) => taffy::MaxTrackSizingFunction::fr(*f),
        Dimension::MinContent => taffy::MaxTrackSizingFunction::min_content(),
        Dimension::MaxContent => taffy::MaxTrackSizingFunction::max_content(),
        Dimension::FitContent => taffy::MaxTrackSizingFunction::max_content(),
        Dimension::FitContentLimit(limit) => match limit.as_ref() {
            Dimension::Length(v) | Dimension::Px(v) => {
                taffy::MaxTrackSizingFunction::fit_content_px(*v)
            }
            Dimension::Percent(p) => taffy::MaxTrackSizingFunction::fit_content_percent(p / 100.0),
            _ => taffy::MaxTrackSizingFunction::auto(),
        },
        Dimension::Calc(e) => match eval_calc_px(e) {
            Some(v) => taffy::MaxTrackSizingFunction::length(v),
            None => taffy::MaxTrackSizingFunction::auto(),
        },
        _ => taffy::MaxTrackSizingFunction::auto(),
    }
}

fn track_size_to_taffy(t: &TrackSize) -> taffy::TrackSizingFunction {
    match t {
        TrackSize::Single(d) => taffy::MinMax {
            min: min_track_to_taffy(d),
            max: max_track_to_taffy(d),
        },
        TrackSize::MinMax(min, max) => taffy::MinMax {
            min: min_track_to_taffy(min),
            max: max_track_to_taffy(max),
        },
        // `repeat()` is handled at the template level; a repeat nested
        // inside another repeat is invalid CSS — collapse to `auto`.
        _ => taffy::MinMax {
            min: taffy::MinTrackSizingFunction::auto(),
            max: taffy::MaxTrackSizingFunction::auto(),
        },
    }
}

/// `grid-template-rows` / `grid-template-columns`: track list with
/// `repeat()` kept as a first-class repetition.
fn track_list_to_template<S: taffy::CheapCloneStr>(
    list: &TrackList,
) -> Vec<taffy::GridTemplateComponent<S>> {
    list.tracks
        .iter()
        .map(|t| match t {
            TrackSize::Repeat(count, tracks) => {
                taffy::GridTemplateComponent::Repeat(taffy::GridTemplateRepetition {
                    count: taffy::RepetitionCount::Count(*count as u16),
                    tracks: tracks.iter().map(track_size_to_taffy).collect(),
                    line_names: Vec::new(),
                })
            }
            single => taffy::GridTemplateComponent::Single(track_size_to_taffy(single)),
        })
        .collect()
}

/// `grid-auto-rows` / `grid-auto-columns`: a flat list of sizing
/// functions — `repeat()` isn't valid here, so expand it inline.
fn track_list_to_auto(list: &TrackList) -> Vec<taffy::TrackSizingFunction> {
    let mut out = Vec::new();
    for t in &list.tracks {
        match t {
            TrackSize::Repeat(count, tracks) => {
                for _ in 0..*count {
                    out.extend(tracks.iter().map(track_size_to_taffy));
                }
            }
            single => out.push(track_size_to_taffy(single)),
        }
    }
    out
}

fn grid_auto_flow_to_taffy(f: GridAutoFlow) -> taffy::GridAutoFlow {
    match f {
        GridAutoFlow::Row => taffy::GridAutoFlow::Row,
        GridAutoFlow::Column => taffy::GridAutoFlow::Column,
        GridAutoFlow::RowDense => taffy::GridAutoFlow::RowDense,
        GridAutoFlow::ColumnDense => taffy::GridAutoFlow::ColumnDense,
        _ => taffy::GridAutoFlow::Row,
    }
}

/// `grid-row` / `grid-column` → taffy start/end placement pair.
fn grid_line_to_taffy<S: taffy::CheapCloneStr>(g: &GridLine) -> taffy::Line<taffy::GridPlacement<S>> {
    use taffy::style_helpers::{TaffyGridLine, TaffyGridSpan};
    let start = match g {
        GridLine::Line(i) => taffy::GridPlacement::from_line_index(*i as i16),
        GridLine::Span(n) => taffy::GridPlacement::from_span(*n as u16),
        // Named lines need the template's line-name table, which
        // kou-style doesn't model yet — fall back to auto-placement.
        _ => taffy::GridPlacement::Auto,
    };
    taffy::Line {
        start,
        end: taffy::GridPlacement::Auto,
    }
}

/// Convert a kou-ui `Style` to a `taffy::Style` for layout computation.
pub fn to_taffy(style: &Style) -> taffy::Style {
    let padding_rect = edges_dim_to_rect_lp(&style.padding);
    let margin_rect = edges_auto_to_rect_lpa(&style.margin);
    let border_rect = border_edges_to_rect_lp(&style.border);
    let inset_rect = edges_auto_to_rect_lpa(&style.inset);

    // The f32 `GapSize` is the legacy short-form; the `Option`-typed
    // `row_gap` / `column_gap` dimensions override it when set.
    let mut gap = gap_size(style.gap);
    if let Some(d) = &style.row_gap {
        gap.height = dim_to_lp(d);
    }
    if let Some(d) = &style.column_gap {
        gap.width = dim_to_lp(d);
    }

    // Honour `overflow_{x,y}` when they've been set away from
    // `Visible`; otherwise fall back to the legacy single-axis field.
    // Known wart: `Visible` doubles as "unset", so an *explicit*
    // `overflow_x(Visible)` cannot win over a non-visible legacy
    // `overflow` — see the field docs on `kou_style::Style`.
    let overflow_x = if style.overflow_x == OverflowAxis::Visible {
        overflow_to_taffy(style.overflow)
    } else {
        overflow_axis_to_taffy(style.overflow_x)
    };
    let overflow_y = if style.overflow_y == OverflowAxis::Visible {
        overflow_to_taffy(style.overflow)
    } else {
        overflow_axis_to_taffy(style.overflow_y)
    };

    taffy::Style {
        display: match style.display {
            Display::Flex | Display::InlineFlex => taffy::Display::Flex,
            Display::Grid | Display::InlineGrid => taffy::Display::Grid,
            Display::None => taffy::Display::None,
            // Everything else (block, inline, table, ...) falls back
            // to block-ish layout for now.
            _ => taffy::Display::Block,
        },
        position: match style.position {
            Position::Absolute | Position::Fixed => taffy::Position::Absolute,
            // Sticky behaves like relative for the layout engine; the
            // sticky paint pass lives in the renderer.
            _ => taffy::Position::Relative,
        },
        size: Size {
            width: opt_dim_to_taffy(style.width.as_ref()),
            height: opt_dim_to_taffy(style.height.as_ref()),
        },
        min_size: Size {
            width: opt_dim_to_taffy(style.min_width.as_ref()),
            height: opt_dim_to_taffy(style.min_height.as_ref()),
        },
        max_size: Size {
            width: opt_dim_to_taffy(style.max_width.as_ref()),
            height: opt_dim_to_taffy(style.max_height.as_ref()),
        },
        padding: padding_rect,
        margin: margin_rect,
        border: border_rect,
        inset: inset_rect,
        // `border-box` is the framework-wide default — `width`,
        // `height`, `min-height`, `max-height` describe the *outer*
        // box, padding and border stay *inside* that budget. Matches
        // Tailwind / React Native / Flutter / Yoga conventions and
        // sidesteps the classic CSS footgun where `width: 100% +
        // padding` overflows the parent by the padding amount.
        //
        // Authors who want CSS-historical `content-box` semantics opt
        // in explicitly via `Style::box_sizing(BoxSizing::ContentBox)`.
        // `BoxSizing::Auto` (the framework default) collapses to
        // border-box here; tag-aware renderers (e.g. `kou_tui`) used to
        // override this for form widgets — that override is now a
        // no-op since the global default already does the right thing.
        box_sizing: match style.box_sizing {
            BoxSizing::ContentBox => taffy::BoxSizing::ContentBox,
            _ => taffy::BoxSizing::BorderBox,
        },
        flex_direction: match style.flex_direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
            _ => taffy::FlexDirection::Row,
        },
        flex_wrap: match style.flex_wrap {
            FlexWrap::NoWrap => taffy::FlexWrap::NoWrap,
            FlexWrap::Wrap => taffy::FlexWrap::Wrap,
            FlexWrap::WrapReverse => taffy::FlexWrap::WrapReverse,
            _ => taffy::FlexWrap::NoWrap,
        },
        justify_content: Some(match style.justify_content {
            JustifyContent::FlexStart | JustifyContent::Start | JustifyContent::Left => {
                taffy::JustifyContent::FlexStart
            }
            JustifyContent::FlexEnd | JustifyContent::End | JustifyContent::Right => {
                taffy::JustifyContent::FlexEnd
            }
            JustifyContent::Center => taffy::JustifyContent::Center,
            JustifyContent::SpaceBetween => taffy::JustifyContent::SpaceBetween,
            JustifyContent::SpaceAround => taffy::JustifyContent::SpaceAround,
            JustifyContent::SpaceEvenly => taffy::JustifyContent::SpaceEvenly,
            JustifyContent::Stretch | JustifyContent::Normal => taffy::JustifyContent::Stretch,
            _ => taffy::JustifyContent::FlexStart,
        }),
        align_items: Some(align_items_to_taffy(style.align_items)),
        align_content: Some(align_content_to_taffy(style.align_content)),
        align_self: style.align_self.map(align_self_to_taffy),
        justify_self: style.justify_self.map(justify_self_to_taffy),
        justify_items: Some(justify_items_to_taffy(style.justify_items)),
        aspect_ratio: style.aspect_ratio.and_then(aspect_ratio_to_taffy),
        gap,
        flex_grow: style.flex_grow.unwrap_or(0.0),
        flex_shrink: style.flex_shrink.unwrap_or(1.0),
        flex_basis: match &style.flex_basis {
            Some(d) => dim_to_taffy(d),
            None => taffy::Dimension::auto(),
        },
        overflow: taffy::Point {
            x: overflow_x,
            y: overflow_y,
        },
        grid_template_rows: track_list_to_template(&style.grid_template_rows),
        grid_template_columns: track_list_to_template(&style.grid_template_columns),
        grid_auto_rows: track_list_to_auto(&style.grid_auto_rows),
        grid_auto_columns: track_list_to_auto(&style.grid_auto_columns),
        grid_auto_flow: grid_auto_flow_to_taffy(style.grid_auto_flow),
        grid_row: grid_line_to_taffy(&style.grid_row),
        grid_column: grid_line_to_taffy(&style.grid_column),
        ..Default::default()
    }
}

fn edges_dim_to_rect_lp(e: &Edges<Dimension>) -> Rect<taffy::LengthPercentage> {
    Rect {
        left: dim_to_lp(&e.left),
        right: dim_to_lp(&e.right),
        top: dim_to_lp(&e.top),
        bottom: dim_to_lp(&e.bottom),
    }
}

fn edges_auto_to_rect_lpa(e: &Edges<DimensionAuto>) -> Rect<taffy::LengthPercentageAuto> {
    Rect {
        left: dim_auto_to_lpa(&e.left),
        right: dim_auto_to_lpa(&e.right),
        top: dim_auto_to_lpa(&e.top),
        bottom: dim_auto_to_lpa(&e.bottom),
    }
}

fn border_edges_to_rect_lp(b: &BorderEdges) -> Rect<taffy::LengthPercentage> {
    // CSS computes a used border-width of 0 for `none` / `hidden`
    // sides, whatever the declared width — the renderer doesn't paint
    // them, so they must not reserve layout space either.
    let side = |s: &BorderSide| match s.style {
        BorderStyle::None | BorderStyle::Hidden => taffy::LengthPercentage::length(0.0),
        _ => dim_to_lp(&s.width),
    };
    Rect {
        left: side(&b.left),
        right: side(&b.right),
        top: side(&b.top),
        bottom: side(&b.bottom),
    }
}

fn gap_size(g: GapSize) -> Size<taffy::LengthPercentage> {
    Size {
        width: taffy::LengthPercentage::length(g.column),
        height: taffy::LengthPercentage::length(g.row),
    }
}
