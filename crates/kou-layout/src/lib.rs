//! Thin wrapper over `taffy` that converts [`kou_style::Style`] into
//! [`taffy::Style`] and re-exports the parts of `taffy` we use.

#![deny(missing_debug_implementations)]

pub use taffy::{
    AvailableSpace, Layout, NodeId as TaffyNodeId, Rect, Size, TaffyError, TaffyResult, TaffyTree,
};

use kou_style::{
    AlignItems, Dimension, Display, Edges, FlexDirection, FlexWrap, GapSize, JustifyContent,
    Overflow, Position, Style,
};

/// Convert a kou `Style` to a `taffy::Style` for layout computation.
pub fn to_taffy(style: &Style) -> taffy::Style {
    let to_dim = |d: Option<Dimension>| -> taffy::Dimension {
        match d {
            Some(Dimension::Length(px)) => taffy::Dimension::length(px),
            Some(Dimension::Percent(pc)) => taffy::Dimension::percent(pc / 100.0),
            Some(Dimension::Auto) | None => taffy::Dimension::auto(),
        }
    };

    let to_lp = |px: f32| -> taffy::LengthPercentage { taffy::LengthPercentage::length(px) };

    let to_lpa =
        |px: f32| -> taffy::LengthPercentageAuto { taffy::LengthPercentageAuto::length(px) };

    let inset_lpa = |d: f32| -> taffy::LengthPercentageAuto {
        if d == 0.0 {
            taffy::LengthPercentageAuto::auto()
        } else {
            taffy::LengthPercentageAuto::length(d)
        }
    };

    let edges_lp = |e: Edges| Rect {
        left: to_lp(e.left),
        right: to_lp(e.right),
        top: to_lp(e.top),
        bottom: to_lp(e.bottom),
    };

    let edges_lpa = |e: Edges| Rect {
        left: to_lpa(e.left),
        right: to_lpa(e.right),
        top: to_lpa(e.top),
        bottom: to_lpa(e.bottom),
    };

    let gap_size = |g: GapSize| Size {
        width: to_lp(g.column),
        height: to_lp(g.row),
    };

    taffy::Style {
        display: match style.display {
            Display::Block => taffy::Display::Block,
            Display::Flex => taffy::Display::Flex,
            Display::Grid => taffy::Display::Grid,
            Display::None => taffy::Display::None,
        },
        position: match style.position {
            Position::Relative => taffy::Position::Relative,
            Position::Absolute => taffy::Position::Absolute,
        },
        size: Size {
            width: to_dim(style.width),
            height: to_dim(style.height),
        },
        min_size: Size {
            width: to_dim(style.min_width),
            height: to_dim(style.min_height),
        },
        max_size: Size {
            width: to_dim(style.max_width),
            height: to_dim(style.max_height),
        },
        padding: edges_lp(style.padding),
        margin: edges_lpa(style.margin),
        border: edges_lp(style.border),
        inset: Rect {
            left: inset_lpa(style.inset.left),
            right: inset_lpa(style.inset.right),
            top: inset_lpa(style.inset.top),
            bottom: inset_lpa(style.inset.bottom),
        },
        flex_direction: match style.flex_direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        },
        flex_wrap: match style.flex_wrap {
            FlexWrap::NoWrap => taffy::FlexWrap::NoWrap,
            FlexWrap::Wrap => taffy::FlexWrap::Wrap,
            FlexWrap::WrapReverse => taffy::FlexWrap::WrapReverse,
        },
        justify_content: Some(match style.justify_content {
            JustifyContent::FlexStart => taffy::JustifyContent::FlexStart,
            JustifyContent::FlexEnd => taffy::JustifyContent::FlexEnd,
            JustifyContent::Center => taffy::JustifyContent::Center,
            JustifyContent::SpaceBetween => taffy::JustifyContent::SpaceBetween,
            JustifyContent::SpaceAround => taffy::JustifyContent::SpaceAround,
            JustifyContent::SpaceEvenly => taffy::JustifyContent::SpaceEvenly,
        }),
        align_items: Some(match style.align_items {
            AlignItems::Stretch => taffy::AlignItems::Stretch,
            AlignItems::FlexStart => taffy::AlignItems::FlexStart,
            AlignItems::FlexEnd => taffy::AlignItems::FlexEnd,
            AlignItems::Center => taffy::AlignItems::Center,
            AlignItems::Baseline => taffy::AlignItems::Baseline,
        }),
        gap: gap_size(style.gap),
        flex_grow: style.flex_grow.unwrap_or(0.0),
        flex_shrink: style.flex_shrink.unwrap_or(1.0),
        flex_basis: match style.flex_basis {
            Some(Dimension::Length(px)) => taffy::Dimension::length(px),
            Some(Dimension::Percent(pc)) => taffy::Dimension::percent(pc / 100.0),
            Some(Dimension::Auto) | None => taffy::Dimension::auto(),
        },
        // Tell taffy about overflow so it populates `Layout::content_size`
        // for clipped / scrollable boxes — the TUI renderer needs that
        // number to clamp wheel-driven scroll offsets.
        overflow: {
            let taffy_overflow = match style.overflow {
                Overflow::Visible => taffy::Overflow::Visible,
                Overflow::Hidden => taffy::Overflow::Hidden,
                Overflow::Scroll => taffy::Overflow::Scroll,
            };
            taffy::Point {
                x: taffy_overflow,
                y: taffy_overflow,
            }
        },
        ..Default::default()
    }
}
