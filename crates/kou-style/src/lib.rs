//! Typed style subset used by every kou-ui renderer.
//!
//! Renderers translate `Style` to whatever the platform speaks
//! (`taffy::Style` for layout, terminal colours for TUI, CSS for web).
//! The point is that the user writes one [`Style`] and it just works
//! everywhere.

#![deny(missing_debug_implementations)]

pub mod animation;
pub mod background;
pub mod border;
pub mod builder;
pub mod color;
pub mod cursor;
pub mod dimension;
pub mod edges;
pub mod enums;
pub mod filter;
pub mod grid;
pub mod shadow;
pub mod style;
pub mod style_set;
pub mod text;
pub mod transform;

pub use animation::{
    Animation, AnimationDirection, AnimationFillMode, AnimationPlayState, IterationCount,
    StepPosition, Time, TimeValue, TimingFunction, Transition, TransitionProperty, WillChange,
};
pub use background::{
    Background, BackgroundAttachment, BackgroundClip, BackgroundLayer, BackgroundPosition,
    BackgroundRepeat, BackgroundSize, BlendMode, ColorStop, ConicGradient, GradientShape,
    GradientSize, LinearGradient, RadialGradient,
};
pub use border::{BorderEdges, BorderRadius, BorderRadiusValue, BorderSide, BorderStyle, Outline};
pub use color::{Color, ParseColorError};
pub use cursor::{Cursor, PointerEventsMode, TouchAction, TouchActionFlags, UserSelect};
pub use dimension::{CalcExpr, Dimension, DimensionAuto};
pub use edges::{EdgeZero, Edges, EdgesAuto, EdgesF32, GapSize};
pub use enums::{
    AlignContent, AlignItems, AlignSelf, Appearance, AspectRatio, BorderCollapse, BoxSizing,
    BreakBetween, BreakInside, CaptionSide, Clear, ClipPath, ColumnFill, ColumnSpan, Contain,
    ContainerType, ContentVisibility, Display, EmptyCells, FieldSizing, FlexDirection, FlexWrap,
    Float, ForcedColorAdjust, ImageRendering, Isolation, JustifyContent, JustifyItems, JustifySelf,
    ListStylePosition, ListStyleType, Mask, ObjectFit, Overflow, OverflowAnchor, OverflowAxis,
    OverscrollBehavior, Position, PrintColorAdjust, Resize, ScrollBehavior, ScrollSnapAlign,
    ScrollSnapStop, ScrollSnapType, ScrollbarColor, ScrollbarGutter, ScrollbarWidth, TableLayout,
    Visibility,
};
pub use filter::FilterFunction;
pub use grid::{GridAutoFlow, GridLine, TrackList, TrackSize};
pub use shadow::BoxShadow;
pub use style::Style;
pub use style_set::{ContainerQuery, MediaQuery, NthSelector, StyleSet};
pub use text::{
    Direction, FontFamilyList, FontFeature, FontStretch, FontStyle, FontVariant, FontVariation,
    FontWeight, Hyphens, LineHeight, OverflowWrap, TextAlign, TextDecoration, TextDecorationLine,
    TextDecorationStyle, TextOverflow, TextShadow, TextTransform, TextWrap, UnicodeBidi,
    WhiteSpace, WordBreak, WritingMode,
};
pub use transform::{
    Angle, AngleValue, BackfaceVisibility, PerspectiveOrigin, TransformFunction, TransformOrigin,
    TransformStyle,
};
