//! Thin wrapper over `taffy` that converts [`kou_style::Style`] into
//! [`taffy::Style`] and re-exports the parts of `taffy` we use.

#![deny(missing_debug_implementations)]

pub use taffy::{
    AvailableSpace, Layout, NodeId as TaffyNodeId, Rect, Size, TaffyError, TaffyResult, TaffyTree,
};

use kou_style::{
    AlignContent, AlignItems, AlignSelf, AspectRatio, BorderEdges, BoxSizing, Dimension,
    DimensionAuto, Display, Edges, FlexDirection, FlexWrap, GapSize, JustifyContent, JustifyItems,
    JustifySelf, Overflow, OverflowAxis, Position, Style,
};

/// Convert a `kou_style::Dimension` to `taffy::Dimension`. Units the
/// layout engine doesn't natively know (font/viewport/container/calc)
/// collapse to `0` here — refining that requires a resolution context
/// (current font size, viewport) and lives in a later phase.
fn dim_to_taffy(d: &Dimension) -> taffy::Dimension {
    match d {
        Dimension::Length(v) | Dimension::Px(v) => taffy::Dimension::length(*v),
        Dimension::Percent(p) => taffy::Dimension::percent(p / 100.0),
        Dimension::Auto => taffy::Dimension::auto(),
        _ => taffy::Dimension::length(0.0),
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

/// Convert a kou-ui `Style` to a `taffy::Style` for layout computation.
pub fn to_taffy(style: &Style) -> taffy::Style {
    let padding_rect = edges_dim_to_rect_lp(&style.padding);
    let margin_rect = edges_auto_to_rect_lpa(&style.margin);
    let border_rect = border_edges_to_rect_lp(&style.border);
    let inset_rect = edges_auto_to_rect_lpa(&style.inset);

    let gap = gap_size(style.gap);

    // Honour `overflow_{x,y}` when they've been set away from
    // `Visible`; otherwise fall back to the legacy single-axis field.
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
    Rect {
        left: dim_to_lp(&b.left.width),
        right: dim_to_lp(&b.right.width),
        top: dim_to_lp(&b.top.width),
        bottom: dim_to_lp(&b.bottom.width),
    }
}

fn gap_size(g: GapSize) -> Size<taffy::LengthPercentage> {
    Size {
        width: taffy::LengthPercentage::length(g.column),
        height: taffy::LengthPercentage::length(g.row),
    }
}
